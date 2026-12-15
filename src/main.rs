mod ai;
mod theme;
use eframe::egui::*;
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
};
const MINT: Color32 = Color32::from_rgb(100, 232, 198);
const IRIS: Color32 = Color32::from_rgb(184, 161, 255);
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
    fn save(&mut self) -> Result<(), String> {
        if self.saved != self.body {
            if fs::read_to_string(&self.path).map_err(|e| e.to_string())? != self.saved {
                return Err("File changed on disk. Save cancelled.".into());
            }
            fs::write(&self.path, &self.body).map_err(|e| e.to_string())?;
            self.saved = self.body.clone();
        }
        Ok(())
    }
}
#[derive(Default)]
struct Studio {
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
        if !path.is_file() || path.metadata().map_or(true, |m| m.len() > 2_000_000) {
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
    fn valid(&self) -> bool {
        self.target.as_ref().is_some_and(|(i, p, s)| {
            *i == self.active && self.docs[*i].pos == *p && self.docs[*i].body == *s
        }) && !self.answer.is_empty()
    }
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.draw(ctx)
    }
}
impl Studio {
    fn draw(&mut self, ctx: &Context) {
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
        TopBottomPanel::top("brand").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.set_height(48.);
                ui.heading(RichText::new("  ◇  V E L O R A    ").color(MINT).strong());
                ui.weak(self.root.file_name().unwrap_or_default().to_string_lossy());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    save |= ui.button(" Save file ").clicked();
                    ui.weak("0.1   /   ALPHA   ");
                });
            });
        });
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MINT, if self.cloud { " CLOUD " } else { " LOCAL " });
                ui.label(&self.status);
            });
        });
        SidePanel::left("tree").default_width(195.).show(ctx, |ui| {
            ui.add_space(14.);
            ui.colored_label(IRIS, "  EXPLORER");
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
                                format!("›   {name}")
                            } else {
                                format!("    {name}")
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
        SidePanel::right("ai").default_width(255.).show(ctx, |ui| {
            ui.add_space(12.);
            ui.heading(RichText::new("✦  Velora AI").color(IRIS));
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
            }
            ui.add_space(16.);
            ui.label("Write a comment, start a new line and request code.");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                complete |= ui.button("Complete code   Ctrl+Space").clicked();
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
            self.answer.clear();
            self.status = "Inserted".into()
        }
        CentralPanel::default().show(ctx, |ui| {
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
                    }
                });
            });
            if let Some(d) = self.docs.get_mut(self.active) {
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
                        if accept && self.answer.is_empty() {
                            out.state
                                .cursor
                                .set_char_range(Some(text::CCursorRange::one(text::CCursor::new(
                                    d.pos,
                                ))));
                            out.state.store(ctx, out.response.id);
                            out.response.request_focus();
                        } else if let Some(c) = out.cursor_range {
                            d.pos = c.primary.ccursor.index
                        }
                    });
                });
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(110.);
                    ui.heading(RichText::new("◇   Welcome to Velora").size(28.).color(MINT));
                    ui.label("Choose a file or create one in Explorer.");
                });
            }
        });
        if complete {
            self.request(ctx, false)
        }
    }
}
fn main() -> eframe::Result {
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .canonicalize()
        .expect("Project folder");
    let mut app = Studio {
        root: root.clone(),
        status: "Ready".into(),
        ..Default::default()
    };
    app.browse(root.clone());
    if root.join("src/main.rs").is_file() {
        app.open(root.join("src/main.rs"))
    }
    eframe::run_native(
        "Velora",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default().with_inner_size([1250., 800.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(23, 24, 37);
            v.extreme_bg_color = Color32::from_rgb(15, 16, 26);
            v.selection.bg_fill = Color32::from_rgb(73, 59, 120);
            cc.egui_ctx.set_visuals(v);
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(9., 7.);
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
