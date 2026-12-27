#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod ai;
mod assistant;
mod console;
mod lsp;
mod market;
mod terminal;
mod theme;
use eframe::egui::*;
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
};
const MINT: Color32 = Color32::from_rgb(100, 232, 198);
const IRIS: Color32 = Color32::from_rgb(184, 161, 255);
const MAX_FILE_BYTES: u64 = 2_000_000;
fn check_save_size(body: &str) -> Result<(), String> {
    if body.len() as u64 > MAX_FILE_BYTES {
        return Err(format!(
            "Not saved: {} bytes exceeds the 2 MB open limit ({} bytes). Shorten the file or split it, then save again.",
            body.len(),
            MAX_FILE_BYTES
        ));
    }
    Ok(())
}
#[derive(Default)]
struct Doc {
    path: PathBuf,
    body: String,
    saved: String,
    pos: usize,
}
fn offset(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |p| p.0)
}
impl Doc {
    fn word_completion(&self) -> Option<String> {
        let prefix = self.prefix();
        let separator = |c: char| !c.is_alphanumeric() && c != '_';
        let token = prefix.rsplit(separator).next()?;
        if token.chars().count() < 3 {
            return None;
        }
        let keywords=match self.path.extension().and_then(|e|e.to_str()){
Some("rs")=>"println!() format!() String Vec::new() Option Result Some None struct impl async return",
Some("py")=>"print() import return range() enumerate() isinstance() lambda class",
Some("js"|"jsx"|"ts"|"tsx")=>"console.log() function const return document.querySelector() async await export",
_=>""
};
        prefix
            .rsplit(separator)
            .chain(keywords.split_whitespace())
            .find_map(|w| {
                w.strip_prefix(token)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            })
    }
    fn prefix(&self) -> String {
        self.body
            .chars()
            .skip(self.pos.saturating_sub(6000))
            .take(self.pos.min(6000))
            .collect()
    }
    fn insert(&mut self, s: &str) {
        self.body.insert_str(offset(&self.body, self.pos), s);
        self.pos += s.chars().count()
    }
    fn write_atomic(&self) -> std::io::Result<()> {
        use std::io::Write;
        let info = fs::symlink_metadata(&self.path)?;
        if !info.is_file() || info.permissions().readonly() {
            return Err(std::io::Error::other("Select a writable regular file"));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(self.path.parent().unwrap())?;
        tmp.write_all(self.body.as_bytes())?;
        tmp.as_file().set_permissions(info.permissions())?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)?;
        Ok(())
    }
    fn save(&mut self) -> Result<(), String> {
        if self.saved != self.body {
            check_save_size(&self.body)?;
            if fs::read_to_string(&self.path).map_err(|e| e.to_string())? != self.saved {
                return Err("File changed on disk. Save cancelled.".into());
            }
            self.write_atomic().map_err(|e| e.to_string())?;
            self.saved = self.body.clone();
        }
        Ok(())
    }
}
#[derive(Default)]
struct Studio {
    assistant: assistant::Assistant,
    language: assistant::Assistant,
    market: market::Market,
    term: Option<terminal::Terminal>,
    debug: Option<terminal::Terminal>,

    console: console::Console,
    folder: String,
    picker: bool,
    find: bool,
    needle: String,
    replacement: String,
    auto: bool,
    due: Option<std::time::Instant>,
    root: PathBuf,
    dir: PathBuf,
    files: Vec<PathBuf>,
    docs: Vec<Doc>,
    active: usize,
    status: String,
    cloud: bool,
    pending: Option<Receiver<Result<String, String>>>,
    target: Option<(usize, usize, String)>,
    answer: String,
    commit: bool,
    confirm: bool,
    exiting: bool,
    new_name: String,
}
impl Studio {
    fn browse(&mut self, path: PathBuf) {
        match fs::read_dir(&path) {
            Ok(entries) => {
                self.dir = path;
                self.files = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        !p.is_symlink()
                            && !matches!(
                                p.file_name().unwrap().to_str(),
                                Some(".git" | "target" | "node_modules")
                            )
                    })
                    .collect();
                self.files.sort_by_key(|p| (!p.is_dir(), p.clone()))
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn open(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.browse(path);
            return;
        }
        if let Some(i) = self.docs.iter().position(|d| d.path == path) {
            self.active = i;
            return;
        }
        if !path.is_file() || path.metadata().map_or(true, |m| m.len() > MAX_FILE_BYTES) {
            self.status = "Open a text file under 2 MB".into();
            return;
        }
        match fs::read_to_string(&path) {
            Ok(body) => {
                self.active = self.docs.len();
                self.docs.push(Doc {
                    path,
                    saved: body.clone(),
                    body,
                    pos: 0,
                });
                self.status = "Ready".into()
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn request(&mut self, ctx: &Context, commit: bool) {
        if self.pending.is_some() {
            return;
        }
        let input = if commit {
            match ai::staged(&self.root) {
                Ok(s) => s,
                Err(e) => {
                    self.status = e;
                    return;
                }
            }
        } else if let Some(d) = self.docs.get(self.active) {
            d.prefix()
        } else {
            return;
        };
        if input.trim().is_empty() {
            self.status = "Place cursor after code or a comment".into();
            return;
        }
        self.target = if commit {
            None
        } else {
            let d = &self.docs[self.active];
            Some((self.active, d.pos, d.body.clone()))
        };
        self.commit = commit;
        self.answer.clear();
        self.status = "Generating…".into();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        let cloud = self.cloud;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(ai::ask(cloud, commit, input));
            ctx.request_repaint();
        });
    }
    fn matches_target(&self) -> bool {
        self.target.as_ref().is_some_and(|(i, p, s)| {
            *i == self.active
                && self
                    .docs
                    .get(*i)
                    .is_some_and(|doc| doc.pos == *p && doc.body == *s)
        })
    }
    fn valid(&self) -> bool {
        self.matches_target() && !self.answer.is_empty()
    }
    fn dismiss(&mut self) {
        self.pending = None;
        self.target = None;
        self.answer.clear();
        self.commit = false;
        self.due = None;
        self.status = "Ready".into();
    }
    fn clear_stale(&mut self) {
        if !self.commit && self.target.is_some() && !self.matches_target() {
            self.dismiss();
        }
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.draw(ctx)
    }
}
impl Studio {
    fn draw(&mut self, ctx: &Context) {
        self.clear_stale();
        if let Some(Ok(r)) = self.pending.as_ref().map(|rx| rx.try_recv()) {
            self.pending = None;
            match r {
                Ok(s) => {
                    self.answer = s;
                    self.status = "Review suggestion".into()
                }
                Err(e) => self.status = e,
            }
        }
        if ctx.input(|i| i.viewport().close_requested())
            && self.docs.iter().any(|d| d.saved != d.body)
            && !self.exiting
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.confirm = true
        }
        if self.confirm {
            Window::new("Unsaved changes")
                .collapsible(false)
                .show(ctx, |ui| {
                    if ui.button("Keep editing").clicked() {
                        self.confirm = false
                    }
                    if ui.button("Discard and exit").clicked() {
                        self.exiting = true;
                        ctx.send_viewport_cmd(ViewportCommand::Close)
                    }
                });
        }
        let mut save = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
        let mut complete = ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Space));
        let mut accept =
            self.valid() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            self.find = !self.find
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.picker = true
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.dismiss();
            self.find = false;
            self.picker = false;
            self.due = None
        }
        TopBottomPanel::top("brand").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(55.);
                let (rect, _) = ui.allocate_exact_size(vec2(33., 33.), Sense::hover());
                ui.painter()
                    .rect_filled(rect, 9., Color32::from_rgb(39, 49, 66));
                let pt = |x, y| rect.min + vec2(x, y);
                ui.painter()
                    .line_segment([pt(7., 8.), pt(16., 25.)], Stroke::new(4_f32, IRIS));
                ui.painter()
                    .line_segment([pt(16., 25.), pt(26., 7.)], Stroke::new(4_f32, MINT));
                ui.heading(
                    RichText::new("Velora")
                        .strong()
                        .size(22.)
                        .color(Color32::WHITE),
                );
                ui.add_space(16.);
                if ui.button("Open folder").clicked() {
                    self.picker = true
                }
                if ui.button("Find").clicked() {
                    self.find = !self.find
                }
                if ui.button("Terminal").clicked() {
                    if let Some(t) = &mut self.term {
                        t.visible = !t.visible
                    } else {
                        match terminal::Terminal::start(ctx, &self.root, None) {
                            Ok(t) => self.term = Some(t),
                            Err(e) => self.status = e.to_string(),
                        }
                    }
                }
                if ui
                    .button("Debug")
                    .on_hover_text("Start pdb on a trusted, saved Python file")
                    .clicked()
                {
                    if let Some(t) = &mut self.debug {
                        t.visible = !t.visible
                    } else if let Some(d) = self.docs.get(self.active).filter(|d| {
                        d.body == d.saved && d.path.extension().is_some_and(|x| x == "py")
                    }) {
                        match terminal::Terminal::start(ctx, &self.root, Some(&d.path)) {
                            Ok(t) => self.debug = Some(t),
                            Err(e) => self.status = e.to_string(),
                        }
                    } else {
                        self.status =
                            "Open and save a trusted Python file to start debugging.".into()
                    }
                }
                if ui.button("Git status").clicked() {
                    self.console
                        .run(ctx, &self.root, "git status --short --branch".into())
                }
                if ui.button("Extensions").clicked() {
                    self.market.open = true
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    save |= ui
                        .add(
                            Button::new(
                                RichText::new("  Save file  ")
                                    .strong()
                                    .color(Color32::from_rgb(9, 31, 36)),
                            )
                            .fill(MINT),
                        )
                        .clicked();
                });
            });
        });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_min_height(26.);
                ui.colored_label(MINT, if self.cloud { "  CLOUD  " } else { "  LOCAL  " });
                ui.separator();
                ui.label(&self.status);
                if let Some(d) = self.docs.get(self.active) {
                    let before = &d.body[..offset(&d.body, d.pos)];
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.weak(format!(
                            "Ln {}    Col {}     UTF-8    ",
                            before.matches('\n').count() + 1,
                            before.rsplit('\n').next().unwrap().chars().count() + 1
                        ));
                    });
                }
            });
        });
        self.console.show(ctx, &self.root);
        if self.term.as_mut().is_some_and(|t| t.show(ctx)) {
            self.term = None
        }
        if self.debug.as_mut().is_some_and(|t| t.show(ctx)) {
            self.debug = None
        }
        self.market.show(ctx, self.docs.get_mut(self.active));
        if self.picker {
            Window::new("Open project folder")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Enter an absolute folder path");
                    ui.add(TextEdit::singleline(&mut self.folder).desired_width(460.));
                    if self.docs.iter().any(|d| d.body != d.saved) {
                        ui.label("Save all edits before switching projects.");
                    } else if self.pending.is_none() && ui.button("Open").clicked() {
                        match PathBuf::from(&self.folder).canonicalize() {
                            Ok(path) if path.is_dir() && fs::read_dir(&path).is_ok() => {
                                *self = Studio {
                                    root: path.clone(),
                                    market: market::Market::load(),
                                    folder: path.display().to_string(),
                                    ..Default::default()
                                };
                                self.browse(path);
                            }
                            _ => self.status = "Could not open folder".into(),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        self.picker = false
                    }
                });
        }
        SidePanel::left("tree").default_width(195.).show(ctx, |ui| {
            ui.add_space(14.);
            ui.horizontal(|ui| {
                ui.colored_label(IRIS, RichText::new("  WORKSPACE").strong().size(12.));
                if ui.small_button("Refresh").clicked() {
                    self.browse(self.dir.clone())
                }
            });
            ui.add_space(10.);
            ui.heading(
                self.dir
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .as_ref(),
            );
            ui.add_space(10.);
            if self.dir != self.root && ui.button("←  Parent").clicked() {
                self.browse(self.dir.parent().unwrap().to_owned())
            }
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.new_name)
                        .desired_width(120.)
                        .hint_text("New file…"),
                );
                if ui.button("+").clicked()
                    && !self.new_name.contains(['/', '\\', ':'])
                    && !self.new_name.is_empty()
                {
                    let p = self.dir.join(&self.new_name);
                    match fs::File::create_new(&p) {
                        Ok(_) => {
                            self.new_name.clear();
                            self.browse(self.dir.clone());
                            self.open(p)
                        }
                        Err(e) => self.status = e.to_string(),
                    }
                }
            });
            ui.separator();
            let mut selected = None;
            ScrollArea::both().show(ui, |ui| {
                for p in &self.files {
                    let folder = p.is_dir();
                    let name = p.file_name().unwrap().to_string_lossy();
                    if ui
                        .selectable_label(
                            self.docs.get(self.active).is_some_and(|d| d.path == *p),
                            RichText::new(if folder {
                                format!("+   {name}")
                            } else {
                                format!("  ·   {name}")
                            })
                            .color(if folder {
                                IRIS
                            } else {
                                Color32::LIGHT_GRAY
                            }),
                        )
                        .clicked()
                    {
                        selected = Some(p.clone())
                    }
                }
            });
            if let Some(p) = selected {
                self.open(p)
            }
        });
        SidePanel::right("ai").default_width(302.).show(ctx, |ui| {
            ui.add_space(12.);
            ui.heading(RichText::new("Assistant").size(19.).strong());
            ui.add_space(5.);
            ui.horizontal(|ui| {
                for (i, title) in ["Code", "Agent", "LSP"].iter().enumerate() {
                    ui.selectable_value(&mut self.assistant.tab, i, *title);
                }
            });
            ui.add_space(8.);
            ui.separator();
            if self.assistant.tab == 2 {
                self.language.tab = 2;
                self.language
                    .panel(ui, &mut self.docs, self.active, &self.root, false, "");
                return;
            }
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cloud, false, "Ollama");
                ui.selectable_value(&mut self.cloud, true, "Cloud");
            });
            if self.cloud {
                ui.colored_label(
                    Color32::GOLD,
                    "Requests send code or staged diff to your cloud API.",
                );
            } else {
                ui.weak("On this device  ·  port 11434");
                if self.assistant.tab == 0 {
                    ui.checkbox(&mut self.auto, "Auto-complete locally");
                }
            }
            ui.add_space(16.);
            if self.assistant.tab == 1 {
                let trace = self
                    .debug
                    .as_ref()
                    .or(self.term.as_ref())
                    .map(|t| t.contents())
                    .unwrap_or_default();
                self.assistant.panel(
                    ui,
                    &mut self.docs,
                    self.active,
                    &self.root,
                    self.cloud,
                    &trace,
                );
                return;
            }
            Frame::new()
                .fill(Color32::from_rgb(32, 40, 60))
                .corner_radius(10.)
                .inner_margin(14.)
                .show(ui, |ui| {
                    ui.colored_label(MINT, RichText::new("Code completion").strong());
                    ui.label("Write a comment or start a line. Press Tab to accept a suggestion.");
                    if ui.button("Complete code    Ctrl+Space").clicked() {
                        complete = true
                    }
                });
            ui.add_space(12.);
            ui.colored_label(IRIS, RichText::new("SOURCE CONTROL").strong().size(12.));
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                if ui.button("Quick commit draft · offline").clicked() {
                    self.target = None;
                    self.commit = true;
                    self.answer.clear();
                    match ai::quick_subject(&self.root) {
                        Ok(s) => {
                            self.answer = s;
                            self.status = "Draft from staged filenames".into()
                        }
                        Err(e) => self.status = e,
                    }
                }
                if ui.button("Suggest commit with AI").clicked() {
                    self.request(ctx, true)
                }
            });
            ui.separator();
            if self.pending.is_some() {
                ui.spinner();
                if ui.button("Dismiss request").clicked() {
                    self.dismiss()
                }
            }
            if !self.answer.is_empty() {
                ui.colored_label(
                    MINT,
                    if self.commit {
                        "COMMIT MESSAGE"
                    } else {
                        "CODE PREVIEW"
                    },
                );
                if self.valid() {
                    accept |= ui.button("Insert   Tab").clicked()
                }
                if ui.button("Dismiss").clicked() {
                    self.dismiss();
                    return;
                }
                if ui.button("Copy").clicked() {
                    ctx.copy_text(self.answer.clone())
                }
                ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        TextEdit::multiline(&mut self.answer)
                            .font(TextStyle::Monospace)
                            .desired_rows(12),
                    );
                });
            }
        });
        if accept && self.valid() {
            self.docs[self.active].insert(&self.answer);
            self.dismiss();
            self.status = "Inserted".into()
        }
        let ghost = self
            .valid()
            .then(|| self.answer.lines().next().unwrap_or("").to_owned());
        let mut offline = None;
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(14, 18, 29))
                    .inner_margin(12.),
            )
            .show(ctx, |ui| {
                let mut close = false;
                ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (i, d) in self.docs.iter().enumerate() {
                            if ui
                                .selectable_label(
                                    i == self.active,
                                    format!(
                                        " {} {} ",
                                        d.path.file_name().unwrap().to_string_lossy(),
                                        if d.saved != d.body { "•" } else { "" }
                                    ),
                                )
                                .clicked()
                            {
                                self.active = i
                            }
                            if i == self.active
                                && d.body == d.saved
                                && ui.small_button("×").on_hover_text("Close tab").clicked()
                            {
                                close = true
                            }
                        }
                    });
                });
                if let Some(d) = self.docs.get(self.active) {
                    if d.body == d.saved && close {
                        if !self.commit {
                            self.dismiss();
                        }
                        self.docs.remove(self.active);
                        self.active = self.active.saturating_sub(1);
                    }
                }
                if let Some(d) = self.docs.get_mut(self.active) {
                    if self.find {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                TextEdit::singleline(&mut self.needle)
                                    .hint_text("Find")
                                    .desired_width(130.),
                            );
                            ui.add(
                                TextEdit::singleline(&mut self.replacement)
                                    .hint_text("Replace")
                                    .desired_width(130.),
                            );
                            if !self.needle.is_empty() {
                                ui.label(format!(
                                    "{} matches",
                                    d.body.matches(&self.needle).count()
                                ));
                                if ui.button("Replace all").clicked() {
                                    d.body = d.body.replace(&self.needle, &self.replacement);
                                    d.pos = 0;
                                }
                            }
                            if ui.button("×").clicked() {
                                self.find = false
                            }
                        });
                    }
                    if save {
                        self.status = d.save().err().unwrap_or("Saved".into())
                    }
                    ui.separator();
                    ui.weak(
                        d.path
                            .strip_prefix(&self.root)
                            .unwrap_or(&d.path)
                            .display()
                            .to_string(),
                    );
                    ui.add_space(10.);
                    ScrollArea::both().id_salt(&d.path).show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            let rows = d.body.matches('\n').count() + 1;
                            ui.label(
                                RichText::new(
                                    (1..=rows)
                                        .map(|i| format!("{i:3}"))
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                )
                                .monospace()
                                .weak(),
                            );
                            let mut layout = |ui: &Ui, text: &str, _: f32| {
                                ui.fonts(|f| f.layout_job(theme::highlight(text)))
                            };
                            let mut out = TextEdit::multiline(&mut d.body)
                                .id_salt(&d.path)
                                .code_editor()
                                .layouter(&mut layout)
                                .margin(0.)
                                .desired_width(f32::INFINITY)
                                .desired_rows(32)
                                .show(ui);
                            if out.response.changed()
                                && (!self.auto || self.cloud)
                                && self.pending.is_none()
                                && !self.commit
                            {
                                if let Some(c) = out.cursor_range {
                                    d.pos = c.primary.ccursor.index;
                                    if c.is_empty()
                                        && d.body[offset(&d.body, d.pos)..]
                                            .lines()
                                            .next()
                                            .unwrap_or("")
                                            .is_empty()
                                    {
                                        offline =
                                            d.word_completion().map(|s| (s, d.pos, d.body.clone()));
                                    }
                                }
                            }
                            if out.response.changed() && self.auto && !self.cloud && !self.commit {
                                self.due = Some(
                                    std::time::Instant::now()
                                        + std::time::Duration::from_millis(750),
                                );
                            }
                            if !out.response.has_focus() {
                                self.due = None;
                            }
                            if accept && self.answer.is_empty() {
                                out.state
                                    .cursor
                                    .set_char_range(Some(text::CCursorRange::one(
                                        text::CCursor::new(d.pos),
                                    )));
                                out.state.store(ctx, out.response.id);
                                out.response.request_focus();
                            } else if let Some(c) = out.cursor_range {
                                d.pos = c.primary.ccursor.index;
                                if let Some(hint) = &ghost {
                                    if out.response.has_focus()
                                        && !out.response.changed()
                                        && c.is_empty()
                                        && d.body[offset(&d.body, d.pos)..]
                                            .lines()
                                            .next()
                                            .unwrap_or("")
                                            .is_empty()
                                    {
                                        let pt = out.galley_pos
                                            + out.galley.pos_from_cursor(&c.primary).min.to_vec2();
                                        ui.painter().with_clip_rect(out.text_clip_rect).text(
                                            pt,
                                            Align2::LEFT_TOP,
                                            hint,
                                            FontId::monospace(15.),
                                            Color32::from_rgb(137, 140, 165),
                                        );
                                    }
                                }
                            }
                        });
                    });
                } else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(110.);
                        ui.heading(RichText::new("Welcome to Velora").size(28.).color(MINT));
                        ui.label("Choose a file or create one in Explorer.");
                    });
                }
            });
        if let Some((s, pos, body)) = offline {
            self.target = Some((self.active, pos, body));
            self.answer = s;
            self.status = "Offline completion · Tab to insert".into();
            ctx.request_repaint();
        }
        if self.cloud || !self.auto || complete || self.commit {
            self.due = None
        }
        if let Some(t) = self.due {
            let wait = t.saturating_duration_since(std::time::Instant::now());
            if wait.is_zero() {
                if self.pending.is_none() {
                    complete = true;
                    self.due = None;
                }
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        if complete {
            self.request(ctx, false)
        }
    }
}
fn startup(path: PathBuf) -> Studio {
    let mut app = Studio {
        market: market::Market::load(),
        status: "Ready".into(),
        ..Default::default()
    };
    let Ok(path) = path.canonicalize() else {
        app.status = "Path not found. Choose a project folder.".into();
        app.picker = true;
        app.folder = path.display().to_string();
        app.root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        app.browse(app.root.clone());
        return app;
    };
    let root = if path.is_file() {
        path.parent().unwrap().to_owned()
    } else {
        path.clone()
    };
    app.root = root.clone();
    app.folder = root.display().to_string();
    app.browse(root.clone());
    if path.is_file() {
        app.open(path)
    } else if root.join("src/main.rs").is_file()
        && !root.join("src").is_symlink()
        && !root.join("src/main.rs").is_symlink()
    {
        app.open(root.join("src/main.rs"))
    }
    app
}
fn main() -> eframe::Result {
    let app = startup(
        std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".")),
    );
    eframe::run_native(
        "Velora",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default().with_inner_size([1250., 800.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut v = Visuals::dark();
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(44, 47, 69);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(67, 68, 99);
            v.widgets.inactive.corner_radius = CornerRadius::same(7);
            v.widgets.hovered.corner_radius = CornerRadius::same(7);
            v.widgets.noninteractive.bg_stroke = Stroke::new(1_f32, Color32::from_rgb(42, 49, 69));
            v.override_text_color = None;
            v.widgets.inactive.fg_stroke.color = Color32::from_rgb(219, 220, 237);
            v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(202, 205, 224);
            v.panel_fill = Color32::from_rgb(21, 26, 41);
            v.extreme_bg_color = Color32::from_rgb(14, 18, 29);
            v.selection.bg_fill = Color32::from_rgb(64, 58, 112);
            cc.egui_ctx.set_visuals(v);
            cc.egui_ctx.style_mut(|s| {
                s.spacing.item_spacing = vec2(7., 6.);
                s.text_styles
                    .insert(TextStyle::Body, FontId::proportional(14.));
                s.text_styles
                    .insert(TextStyle::Button, FontId::proportional(14.));
                s.spacing.button_padding = vec2(10., 8.);
                s.text_styles
                    .insert(TextStyle::Monospace, FontId::monospace(15.));
            });
            Ok(Box::new(app))
        }),
    )
}
#[test]
fn unicode() {
    let mut d = Doc {
        body: "λab".into(),
        pos: 1,
        ..Default::default()
    };
    assert_eq!(d.prefix(), "λ");
    d.insert("é");
    assert_eq!(d.body, "λéab")
}
#[test]
fn editor_frame() {
    let ctx = Context::default();
    let mut app = Studio::default();
    app.open(PathBuf::from("Cargo.toml"));
    assert_eq!(app.docs.len(), 1);
    let frame = ctx.run(RawInput::default(), |ctx| app.draw(ctx));
    assert!(!frame.shapes.is_empty());
}
#[test]
fn stale_completion() {
    let mut app = Studio::default();
    app.docs.push(Doc::default());
    app.target = Some((0, 0, String::new()));
    app.answer = "test".into();
    assert!(app.valid());
    app.docs[0].body.push('x');
    assert!(!app.valid());
}
#[test]
fn protects_external_edits() {
    let path = std::env::temp_dir().join(format!("velora-save-{}", std::process::id()));
    fs::File::create_new(&path).unwrap();
    let mut doc = Doc {
        path: path.clone(),
        body: "first".into(),
        ..Default::default()
    };
    doc.save().unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "first");
    fs::write(&path, "external").unwrap();
    doc.body = "second".into();
    assert!(doc.save().is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "external");
    fs::remove_file(path).unwrap();
}
#[test]
fn refuses_saving_over_open_limit() {
    assert!(check_save_size(&"a".repeat(MAX_FILE_BYTES as usize)).is_ok());
    let over = "a".repeat(MAX_FILE_BYTES as usize + 1);
    let err = check_save_size(&over).unwrap_err();
    assert!(err.contains(&(MAX_FILE_BYTES + 1).to_string()));
    assert!(err.contains(&MAX_FILE_BYTES.to_string()));
    // Byte length, not char count: multibyte text crosses earlier.
    assert!(check_save_size(&"é".repeat(1_000_001)).is_err());
    let path = std::env::temp_dir().join(format!("velora-oversize-{}", std::process::id()));
    fs::write(&path, "small").unwrap();
    let mut doc = Doc {
        path: path.clone(),
        body: over,
        saved: "small".into(),
        ..Default::default()
    };
    assert!(doc.save().is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "small");
    fs::remove_file(path).unwrap();
}
#[test]
fn offline_completion() {
    let mut doc = Doc {
        path: "demo.py".into(),
        body: "pri".into(),
        pos: 3,
        ..Default::default()
    };
    assert_eq!(doc.word_completion().as_deref(), Some("nt()"));
    doc.body = "customer_id = 1\ncust".into();
    doc.pos = doc.body.chars().count();
    assert_eq!(doc.word_completion().as_deref(), Some("omer_id"));
}

#[test]
fn startup_handles_files_and_missing_paths() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("example.py");
    assert!(startup(file.clone()).picker);
    fs::write(&file, "print(42)").unwrap();
    let app = startup(file);
    assert_eq!(app.root, dir.path().canonicalize().unwrap());
    assert_eq!(app.docs[0].body, "print(42)");
}
#[test]
fn stale_requests_cannot_reappear() {
    let mut app = Studio::default();
    app.docs.push(Doc::default());
    app.target = Some((0, 0, String::new()));
    let (tx, rx) = channel();
    app.pending = Some(rx);
    app.docs.clear();
    app.clear_stale();
    assert!(tx.send(Ok("late".into())).is_err());
    assert!(!app.valid());
}
