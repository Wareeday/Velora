use super::{IRIS, MINT};
use eframe::egui::{text::LayoutJob, *};
pub fn highlight(src: &str) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut rest = src;
    while !rest.is_empty() {
        let first = rest.chars().next().unwrap();
        let (n, color) = if rest.starts_with("//") || rest.starts_with("# ") {
            (
                rest.find('\n').unwrap_or(rest.len()),
                Color32::from_rgb(132, 149, 176),
            )
        } else if first == '"' {
            let mut escaped = false;
            let mut n = 1;
            for c in rest[1..].chars() {
                n += c.len_utf8();
                if c == '\n' || (c == '"' && !escaped) {
                    break;
                }
                escaped = c == '\\' && !escaped;
            }
            (n, MINT)
        } else if first.is_alphanumeric() || first == '_' {
            let n = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            let color = match &rest[..n] {
                "let" | "fn" | "for" | "struct" | "if" | "else" | "pub" | "use" | "mod"
                | "match" | "in" | "return" | "const" | "mut" | "impl" | "self" | "def"
                | "class" | "import" | "function" | "async" | "await" | "true" | "false" => IRIS,
                _ if first.is_numeric() => Color32::from_rgb(255, 183, 132),
                _ if rest[n..].starts_with('(') => Color32::from_rgb(119, 194, 255),
                _ => Color32::from_gray(222),
            };
            (n, color)
        } else {
            (first.len_utf8(), Color32::from_gray(172))
        };
        job.append(
            &rest[..n],
            0.,
            TextFormat::simple(FontId::monospace(15.), color),
        );
        rest = &rest[n..];
    }
    job
}
#[test]
fn preserves_content() {
    let s = "fn π() { \"🌎\" } // hello\n";
    assert_eq!(highlight(s).text, s)
}
