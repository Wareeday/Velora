use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::channel,
    time::Duration,
};
fn send(writer: &mut impl Write, v: Value) -> std::io::Result<()> {
    let s = v.to_string();
    write!(writer, "Content-Length: {}\r\n\r\n{}", s.len(), s)?;
    writer.flush()
}
fn receive(r: &mut impl BufRead) -> std::io::Result<Value> {
    let mut len = 0;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Err(std::io::Error::other("Language server closed"));
        }
        if line.trim().is_empty() {
            break;
        }
        if let Some(s) = line.to_lowercase().strip_prefix("content-length:") {
            len = s.trim().parse::<usize>().unwrap_or(0)
        }
    }
    if !(1..=8388608).contains(&len) {
        return Err(std::io::Error::other("Invalid LSP frame"));
    }
    let mut data = vec![0; len];
    r.read_exact(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}
fn position(prefix: &str) -> Value {
    json!({"line":prefix.matches('\n').count(),"character":prefix.rsplit('\n').next().unwrap().encode_utf16().count()})
}
pub fn request(
    root: &Path,
    file: &Path,
    code: String,
    pos: usize,
    complete: bool,
) -> Result<String, String> {
    let (exe, lang, args) = match file.extension().and_then(|s| s.to_str()) {
        Some("py") => ("pyright-langserver", "python", true),
        Some("rs") => ("rust-analyzer", "rust", false),
        Some("js") => ("typescript-language-server", "javascript", true),
        Some("ts") => ("typescript-language-server", "typescript", true),
        Some("cpp" | "hpp") => ("clangd", "cpp", false),
        Some("c" | "h") => ("clangd", "c", false),
        _ => return Err("LSP supports Python, Rust, C/C++, JavaScript and TypeScript".into()),
    };
    let mut cmd = Command::new(if cfg!(windows) && args {
        format!("{exe}.cmd")
    } else {
        exe.to_owned()
    });
    if args {
        cmd.arg("--stdio");
    }
    let mut child = cmd
        .current_dir(root)
        .env_remove("VELORA_API_KEY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Install {exe} on PATH. {e}"))?;
    let mut writer = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let root_uri = url::Url::from_directory_path(root).unwrap().to_string();
    let uri = url::Url::from_file_path(file).unwrap().to_string();
    let cursor = position(&code[..super::offset(&code, pos)]);
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let reply = (|| -> std::io::Result<String> {
            send(
                &mut writer,
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"processId":null,"rootUri":root_uri,"capabilities":{}}}),
            )?;
            loop {
                let v = receive(&mut reader)?;
                if v.get("method").is_some() {
                    if let Some(id) = v.get("id") {
                        send(&mut writer, json!({"jsonrpc":"2.0","id":id,"result":null}))?;
                    }
                    continue;
                }
                if !v["error"].is_null() {
                    return Err(std::io::Error::other(v["error"].to_string()));
                }
                if v["id"] == 1 {
                    send(
                        &mut writer,
                        json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
                    )?;
                    send(
                        &mut writer,
                        json!({"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":uri,"languageId":lang,"version":1,"text":code}}}),
                    )?;
                    let method = if complete {
                        "textDocument/completion"
                    } else {
                        "textDocument/hover"
                    };
                    send(
                        &mut writer,
                        json!({"jsonrpc":"2.0","id":2,"method":method,"params":{"textDocument":{"uri":uri},"position":cursor}}),
                    )?;
                } else if v["id"] == 2 {
                    let result = &v["result"];
                    let text = if complete {
                        result
                            .as_array()
                            .or_else(|| result["items"].as_array())
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v["label"].as_str())
                            .take(60)
                            .collect::<Vec<_>>()
                            .join("\n")
                    } else {
                        let c = &result["contents"];
                        if c.is_null() {
                            String::new()
                        } else {
                            c["value"]
                                .as_str()
                                .or_else(|| c.as_str())
                                .map(str::to_owned)
                                .unwrap_or_else(|| c.to_string())
                        }
                    };
                    return Ok(if text.is_empty() {
                        "No result here. Move the cursor to a symbol.".into()
                    } else {
                        text
                    });
                }
            }
        })();
        let _ = tx.send(reply);
    });
    let reply = rx.recv_timeout(Duration::from_secs(20));
    let _ = child.kill();
    let _ = child.wait();
    reply
        .map_err(|_| "Language server timed out".to_string())?
        .map_err(|e| e.to_string())
}
#[test]
fn frames() {
    let mut data = vec![];
    let v = json!({"id":1,"text":"λ"});
    send(&mut data, v.clone()).unwrap();
    assert_eq!(receive(&mut &data[..]).unwrap(), v);
    assert_eq!(position("abc\n🌎"), json!({"line":1,"character":2}))
}
#[test]
#[ignore = "requires pyright-langserver"]
fn live_pyright() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("demo.py");
    let text = "x: int = 42\nx\n";
    std::fs::write(&p, text).unwrap();
    let answer = request(d.path(), &p, text.into(), 12, false).unwrap();
    assert!(answer.contains("int") || answer.contains("42"), "{answer}");
    let list = request(d.path(), &p, "x='test'\nx.".into(), 11, true).unwrap();
    assert!(list.contains("upper"), "{list}")
}
