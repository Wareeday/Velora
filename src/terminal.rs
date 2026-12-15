use eframe::egui::*;
use portable_pty::*;
use std::{
    io::{Read, Write},
    path::Path,
    sync::{Arc, Mutex},
};
pub struct Terminal {
    _child: Box<dyn Child + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    screen: Arc<Mutex<vt100::Parser>>,
    input: String,
    pub visible: bool,
    debug: bool,
}
impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self._child.kill();
        let _ = self._child.wait();
    }
}
impl Terminal {
    pub fn start(
        ctx: &Context,
        root: &Path,
        debug: Option<&Path>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let pair = native_pty_system().openpty(PtySize {
            rows: 22,
            cols: 110,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut cmd = if let Some(file) = debug {
            let mut py = CommandBuilder::new(if cfg!(windows) { "python" } else { "python3" });
            py.args(["-m", "pdb"]);
            py.arg(file);
            py
        } else {
            CommandBuilder::new(if cfg!(windows) {
                "cmd.exe".to_string()
            } else {
                std::env::var("SHELL").unwrap_or("/bin/sh".into())
            })
        };
        cmd.cwd(root);
        cmd.env_remove("VELORA_API_KEY");
        cmd.env("TERM", "xterm-256color");
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let child = pair.slave.spawn_command(cmd)?;
        let screen = Arc::new(Mutex::new(vt100::Parser::new(22, 110, 1000)));
        let sink = screen.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut buf = [0; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                sink.lock().unwrap().process(&buf[..n]);
                ctx.request_repaint();
            }
        });
        Ok(Self {
            _child: child,
            _master: pair.master,
            writer,
            screen,
            input: String::new(),
            visible: true,
            debug: debug.is_some(),
        })
    }
    pub fn contents(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }
    fn send(&mut self, s: &str) {
        let _ = self.writer.write_all(s.as_bytes());
        let _ = self.writer.flush();
    }
    pub fn show(&mut self, ctx: &Context) -> bool {
        let mut close = false;
        if self.visible {
            TopBottomPanel::bottom(if self.debug { "debug" } else { "pty" })
                .resizable(true)
                .default_height(248.)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            super::MINT,
                            if self.debug {
                                "PYTHON DEBUG"
                            } else {
                                "TERMINAL"
                            },
                        );
                        if self.debug {
                            for (label, line) in [
                                ("Next", "n"),
                                ("Step", "s"),
                                ("Continue", "c"),
                                ("Stack", "w"),
                                ("Locals", "p locals()"),
                            ] {
                                if ui.button(label).clicked() {
                                    self.send(&format!("{line}\r"))
                                }
                            }
                        }
                        if ui.button("Ctrl+C").clicked() {
                            self.send("\x03")
                        }
                        if ui.button("Hide").clicked() {
                            self.visible = false
                        }
                        close = ui.button("End session").clicked();
                    });
                    let remaining = (ui.available_height() - 42.).max(50.);
                    ScrollArea::both()
                        .max_height(remaining)
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.monospace(self.contents());
                        });
                    ui.horizontal(|ui| {
                        let entry = ui.add(
                            TextEdit::singleline(&mut self.input)
                                .desired_width(ui.available_width() - 90.)
                                .hint_text(if self.debug {
                                    "p variable  •  break 12  •  help"
                                } else {
                                    "Enter a command or reply to the running program"
                                }),
                        );
                        if ui.button("Send").clicked()
                            || entry.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                        {
                            let line = std::mem::take(&mut self.input);
                            self.send(&format!("{line}\r"));
                            entry.request_focus();
                        }
                    });
                });
        }
        close
    }
}
#[cfg(all(test, target_os = "linux"))]
#[test]
fn live_debugger() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("demo.py");
    std::fs::write(&file, "x=40+2\nprint(x)\n").unwrap();
    let mut t = Terminal::start(&Context::default(), dir.path(), Some(&file)).unwrap();
    t.send("n\rp x\r");
    for _ in 0..100 {
        if t.contents().contains("42") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50))
    }
    panic!("{}", t.contents())
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn persistent_shell() {
    let dir = tempfile::tempdir().unwrap();
    let mut terminal = Terminal::start(&Context::default(), dir.path(), None).unwrap();
    terminal.send("velora_value=314\r");
    terminal.send("echo result-$velora_value\r");
    for _ in 0..100 {
        if terminal.contents().contains("result-314") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{}", terminal.contents())
}
