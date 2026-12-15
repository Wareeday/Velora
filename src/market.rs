use super::*;
const CATALOG:&[(&str,&str,&str,&str)]=&[
("Rust Essentials","rs","Rust entry point","fn main() {\n    println!(\"Hello, Velora!\");\n}\n"),
("Python Starter","py","Python main guard","def main():\n    print('Hello, Velora!')\n\nif __name__ == '__main__':\n    main()\n"),
("Web Basics","html","Accessible HTML page","<!doctype html>\n<html lang=\"en\">\n<head><meta charset=\"utf-8\"><title>Velora</title></head>\n<body><main><h1>Hello</h1></main></body>\n</html>\n"),
("React Kit","tsx","Functional component","export function Welcome() {\n  return <h1>Hello, Velora!</h1>;\n}\n"),
("JS Async","js","Fetch JSON with error checking","async function load(url) {\n  const response = await fetch(url);\n  if (!response.ok) throw new Error(response.statusText);\n  return response.json();\n}\n"),
("C++ Essentials","cpp","Standard output example","#include <iostream>\nint main() {\n    std::cout << \"Hello, Velora!\" << std::endl;\n}\n")];
#[derive(Default)]
pub struct Market {
    pub open: bool,
    query: String,
    enabled: Vec<String>,
    path: PathBuf,
    error: String,
}
impl Market {
    pub fn load() -> Self {
        let home = std::env::var_os(if cfg!(windows) { "APPDATA" } else { "HOME" })
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        Self::from(home.join(".velora/extensions.json"))
    }
    fn from(path: PathBuf) -> Self {
        Self {
            enabled: fs::read(&path)
                .ok()
                .and_then(|s| serde_json::from_slice(&s).ok())
                .unwrap_or_default(),
            path,
            ..Default::default()
        }
    }
    fn toggle(&mut self, name: &str) -> std::io::Result<()> {
        let mut items = self.enabled.clone();
        if items.iter().any(|s| s == name) {
            items.retain(|s| s != name)
        } else {
            items.push(name.into())
        }
        let parent = self.path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let temp = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(temp.as_file(), &items)?;
        temp.persist(&self.path)?;
        self.enabled = items;
        Ok(())
    }
    pub fn show(&mut self, ctx: &Context, doc: Option<&mut Doc>) {
        if !self.open {
            return;
        }
        let mut insert = None;
        Window::new("Extension marketplace")
            .default_width(460.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.weak("Curated offline snippets   /   No executable plugins");
                ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text("Search extensions")
                        .desired_width(f32::INFINITY),
                );
                for &(name, lang, desc, body) in CATALOG {
                    if !format!("{name} {lang} {desc}")
                        .to_lowercase()
                        .contains(&self.query.to_lowercase())
                    {
                        continue;
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.colored_label(MINT, name);
                            ui.weak(desc);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let active = self.enabled.iter().any(|e| e == name);
                            if ui
                                .button(if active { "Remove" } else { "Install" })
                                .clicked()
                            {
                                if let Err(e) = self.toggle(name) {
                                    self.error = e.to_string()
                                }
                            }
                            if active
                                && ui
                                    .add_enabled(doc.is_some(), Button::new("Insert"))
                                    .clicked()
                            {
                                insert = Some(body)
                            }
                        });
                    });
                }
                ui.label(&self.error);
                if ui.button("Done").clicked() {
                    self.open = false
                }
            });
        if let (Some(d), Some(text)) = (doc, insert) {
            d.insert(text);
            self.open = false
        }
    }
}
#[test]
fn installation() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("demo.json");
    let mut m = Market::from(p.clone());
    m.toggle("Rust Essentials").unwrap();
    assert_eq!(Market::from(p.clone()).enabled.len(), 1);
    m.toggle("Rust Essentials").unwrap();
    assert!(Market::from(p).enabled.is_empty())
}
