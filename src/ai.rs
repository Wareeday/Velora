use serde_json::{json, Value};
use std::{env, path::Path, process::Command, time::Duration};
pub fn staged(root: &Path) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "diff",
            "--cached",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Open a Git project first.".into());
    }
    if out.stdout.is_empty() {
        return Err("Stage changes with git add first.".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .chars()
        .take(12000)
        .collect())
}
pub fn ask(cloud: bool, commit: bool, input: String) -> Result<String, String> {
    custom(
        cloud,
        if commit {
            "Write one short conventional commit subject in English. Output the subject only."
        } else {
            "Continue code at the cursor. Implement the last comment. Write new comments in English. Output only new code without markdown or repeated prefix."
        },
        input,
    )
}
pub fn custom(cloud: bool, instruction: &str, input: String) -> Result<String, String> {
    let (url, model) = if cloud {
        (
            env::var("VELORA_URL").unwrap_or("https://api.openai.com/v1/chat/completions".into()),
            env::var("VELORA_CLOUD_MODEL").unwrap_or("gpt-4o-mini".into()),
        )
    } else {
        (
            "http://127.0.0.1:11434/v1/chat/completions".into(),
            env::var("VELORA_LOCAL_MODEL").unwrap_or("qwen2.5-coder:1.5b".into()),
        )
    };
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(90))
        .build();
    let mut req = agent.post(&url);
    if cloud {
        if !url.starts_with("https://") {
            return Err("Cloud requires HTTPS".into());
        }
        let key = env::var("VELORA_API_KEY").map_err(|_| "Set VELORA_API_KEY first")?;
        req = req.set("Authorization", &format!("Bearer {key}"));
    }
    generate(req, model, instruction, input)
}
fn generate(
    req: ureq::Request,
    model: String,
    instruction: &str,
    input: String,
) -> Result<String, String> {
    let result:Value=req.send_json(json!({"model":model,"messages":[{"role":"system","content":instruction},{"role":"user","content":input}],"max_tokens":1200})).map_err(|e|format!("AI request failed. Check model and server. {e}"))?.into_json().map_err(|e|e.to_string())?;
    parse(&result)
}
fn parse(v: &Value) -> Result<String, String> {
    v["choices"][0]["message"]["content"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .ok_or("No suggestion returned".into())
}
#[test]
fn response() {
    assert_eq!(
        parse(&json!({"choices":[{"message":{"content":"  x"}}]})).unwrap(),
        "  x"
    );
    assert!(parse(&Value::Null).is_err())
}
#[test]
fn staged_only() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("velora-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    assert!(Command::new("git")
        .current_dir(&dir)
        .args(["init", "-q"])
        .status()
        .unwrap()
        .success());
    assert!(staged(&dir).is_err());
    fs::write(dir.join("example"), "first").unwrap();
    assert!(Command::new("git")
        .current_dir(&dir)
        .args(["add", "example"])
        .status()
        .unwrap()
        .success());
    fs::write(dir.join("example"), "second").unwrap();
    assert_eq!(quick_subject(&dir).unwrap(), "chore: add example");
    let diff = staged(&dir).unwrap();
    assert!(diff.contains("+first") && !diff.contains("second"));
    fs::remove_dir_all(dir).unwrap();
}

pub fn quick_subject(root: &Path) -> Result<String, String> {
    let output = Command::new("git")
        .current_dir(root)
        .args(["diff", "--cached", "--name-status", "-z", "--no-renames"])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Open a Git project first".into());
    }
    let data = String::from_utf8_lossy(&output.stdout);
    let fields: Vec<_> = data.split_terminator('\0').collect();
    if fields.len() < 2 {
        return Err("Stage changes with git add first".into());
    }
    let verb = match fields[0] {
        "A" => "add",
        "D" => "remove",
        _ => "update",
    };
    let count = fields.len() / 2;
    let scope = if fields.chunks_exact(2).all(|p| p[1].ends_with(".md")) {
        "docs"
    } else {
        "chore"
    };
    let first = fields[1].replace(['\n', '\r'], " ");
    Ok(if count == 1 {
        format!("{scope}: {verb} {first}")
    } else {
        format!("{scope}: update {count} files including {first}")
    })
}
#[test]
fn local_protocol() {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "http://{}/v1/chat/completions",
        server.local_addr().unwrap()
    );
    let mock = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut len = 0;
        for line in reader.by_ref().lines() {
            let line = line.unwrap().to_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(n) = line.strip_prefix("content-length: ") {
                len = n.parse().unwrap()
            }
        }
        let mut data = vec![0; len];
        reader.read_exact(&mut data).unwrap();
        let payload: Value = serde_json::from_slice(&data).unwrap();
        assert_eq!(payload["messages"][1]["content"], "// greet");
        let body = r#"{"choices":[{"message":{"content":"hello()"}}]}"#;
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    });
    assert_eq!(
        generate(
            ureq::post(&url),
            "demo".into(),
            "continue",
            "// greet".into()
        )
        .unwrap(),
        "hello()"
    );
    mock.join().unwrap();
}
