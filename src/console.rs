use eframe::egui::*;
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{channel, Receiver, Sender},
};

#[derive(Default)]
pub struct Console {
    pub open: bool,
    command: String,
    log: String,
    job: Option<(Receiver<String>, Sender<()>)>,
}
fn shell(line: &str) -> Command {
    #[cfg(windows)]
    let mut cmd = Command::new("cmd.exe");
    #[cfg(windows)]
    cmd.args(["/D", "/C", line]);
    #[cfg(not(windows))]
    let mut cmd = Command::new("/bin/sh");
    #[cfg(not(windows))]
    cmd.args(["-c", line]);
    cmd
}
fn capture(mut pipe: impl Read) -> String {
    let mut buf = Vec::new();
    let _ = pipe.by_ref().take(128000).read_to_end(&mut buf);
    let _ = std::io::copy(&mut pipe, &mut std::io::sink());
    String::from_utf8_lossy(&buf).into_owned()
}
impl Console {
    pub fn run(&mut self, ctx: &Context, root: &Path, line: String) {
        self.open = true;
        if self.job.is_some() || line.trim().is_empty() {
            return;
        }
        let mut cmd = shell(&line);
        cmd.current_dir(root)
            .env_remove("VELORA_API_KEY")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        self.log = format!("$ {line}\n");
        let (tx, rx) = channel();
        let (stop, cancel) = channel();
        self.job = Some((rx, stop));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> std::io::Result<String> {
                let mut child = cmd.spawn()?;
                let stdout = child.stdout.take().unwrap();
                let stderr = child.stderr.take().unwrap();
                let a = std::thread::spawn(move || capture(stdout));
                let b = std::thread::spawn(move || capture(stderr));
                loop {
                    if let Some(status) = child.try_wait()? {
                        return Ok(format!(
                            "{}{}\n{status}",
                            a.join().unwrap_or_default(),
                            b.join().unwrap_or_default()
                        ));
                    }
                    if !matches!(cancel.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Ok("Shell stopped. Child processes may still be running.".into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(60))
                }
            })();
            let _ = tx.send(result.unwrap_or_else(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
    pub fn show(&mut self, ctx: &Context, root: &Path) {
        if let Some(Ok(s)) = self.job.as_ref().map(|j| j.0.try_recv()) {
            self.log.push_str(&s);
            self.job = None;
        }
        if !self.open {
            return;
        }
        TopBottomPanel::bottom("console")
            .resizable(true)
            .default_height(190.)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Command");
                    let input = ui.add(
                        TextEdit::singleline(&mut self.command)
                            .hint_text("Run a trusted command in this folder")
                            .desired_width(360.),
                    );
                    if let Some((_, stop)) = &self.job {
                        ui.spinner();
                        if ui.button("Stop shell").clicked() {
                            let _ = stop.send(());
                        }
                    } else if ui.button("Run").clicked()
                        || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                    {
                        self.run(ctx, root, self.command.clone())
                    }
                    if ui.button("Hide").clicked() {
                        self.open = false
                    }
                });
                ScrollArea::both().show(ui, |ui| {
                    ui.monospace(&self.log);
                });
            });
    }
}
#[test]
fn shell_works() {
    let out = shell("echo Velora").output().unwrap();
    assert_eq!(capture(out.stdout.as_slice()).trim(), "Velora")
}
