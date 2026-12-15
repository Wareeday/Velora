# Velora • 0.1 alpha

A native desktop code editor written in Rust with eframe/egui and OpenGL. Original implementation, MIT licensed. No account, telemetry, cloud service or model is required to edit files. External models and services have their own terms.

## First launch

Install stable Rust with Cargo from https://rustup.rs and Git from https://git-scm.com. Windows needs the MSVC C++ build tools, macOS needs Xcode Command Line Tools, and Linux needs a C compiler, pkg-config, X11 or Wayland and OpenGL drivers. On Ubuntu try `sudo apt install build-essential pkg-config libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev`.

Extract the archive, open a terminal in the folder containing Cargo.toml and run

    cargo run --locked --release -- .

The first build downloads Rust dependencies. To open another project replace the final dot with a quoted folder path. The compiled program is in target/release/velora (velora.exe on Windows).

## Pehli file

Explorer mein “New file…” mein hello.py likhein aur + dabayein. File mein `# print hello` likh kar Enter dabayein. Ollama chal raha ho to Ctrl+Space se suggestion mangwayein. Preview parhein, phir Tab ya Insert se code lagayein. Ctrl+S (Mac par Cmd+S) se save karein.

- Select a file to open it in a tab. Dots indicate unsaved edits. Save writes the active file. Reopen the app to change project roots.
- For local suggestions install https://ollama.com, start Ollama and run `ollama pull qwen2.5-coder:1.5b`. Set VELORA_LOCAL_MODEL before launch to use another installed chat model. Velora uses the local OpenAI-compatible chat endpoint on port 11434.
- To try Git drafts in a repository, save a file and stage it in your terminal with `git add hello.py`. Choose **Quick commit draft** for a filename-based subject or **Suggest commit with AI** for a model-generated message. Edit and copy the result. Velora never stages, commits or pushes.
- Optional cloud mode uses VELORA_API_KEY set in the launch environment. VELORA_URL defaults to https://api.openai.com/v1/chat/completions and VELORA_CLOUD_MODEL defaults to gpt-4o-mini. Use a trusted HTTPS chat completions endpoint. Select Cloud in the sidebar to opt in. Provider fees may apply. Keep keys out of source files.

## Privacy and limitations

Each explicit completion request sends up to 6,000 characters before the cursor. AI commit requests send the first 12,000 characters of the staged diff, potentially including other files in the repository. Check for secrets first. There is no automatic redaction. Local mode does not fall back to cloud. Review generated output before use.

This alpha targets small UTF-8 files under 2 MB in trusted projects. Keep backups. Saving checks disk contents before writing directly. Highlighting is lexical. Completions are requested manually and shown in a side panel. No inline predictions, terminal, LSP, extension host, signed installers or performance guarantees yet.

## Contributing

Run `cargo fmt --check`, `cargo test --locked` and `cargo build --locked`. Tests use local temporary files, Git, a loopback mock HTTP server and a headless egui frame. CI is configured for Linux, Windows and macOS. Include OS, Rust version and reproduction steps with bug reports. Remove private code and credentials.

The UI and document state live in src/main.rs, Git and AI adapters in src/ai.rs, and syntax colors in src/theme.rs. Next priorities are atomic saves, large-file rendering, inline completions, language servers and platform packaging.
