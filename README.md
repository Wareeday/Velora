# Velora • 0.2 alpha

A native desktop code editor written in Rust with eframe/egui and OpenGL. Original implementation, MIT licensed. No account, telemetry, cloud service or model is required to edit files. External models and services have their own terms.

![Velora desktop on Linux](packaging/preview.png)

## Desktop app

Download the package for your platform from the [build artifacts](https://github.com/Wareeday/Velora/actions) after the matching job succeeds. On Debian or Ubuntu for x86-64 run `sudo apt install ./Velora-0.2-linux-amd64.deb` from the download folder. Windows builds are portable ZIPs. macOS builds contain an ad-hoc signed app. These are development packages without publisher verification or notarization.

- **Open folder** (Ctrl/Cmd+O) accepts a folder path. Save all edits first.
- **Find** (Ctrl/Cmd+F) counts literal matches and replaces all matches in the current buffer.
- **Console** executes a command in the project folder and shows output after exit. Each command gets a new shell. Only run trusted commands. Stop terminates the shell and may leave subprocesses running. Git status uses the same console.
- **Offline completion** suggests earlier identifiers and a small set of language snippets at the end of a line. Type `pri` in a Python file and press Tab. Escape dismisses a suggestion.
- **Auto-complete locally** requests suggestions from Ollama after a typing pause. Cloud requests are always manual.

## Build from source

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

Each completion request sends up to 6,000 characters before the cursor. AI commit requests send the first 12,000 characters of the staged diff, potentially including other files in the repository. Check for secrets first. There is no automatic redaction. Local mode does not fall back to cloud. Review generated output before use.

This alpha targets small UTF-8 files under 2 MB in trusted projects. Keep backups. Saving checks disk contents and replaces the file via a temporary file. Hard links and custom metadata may not be preserved. Highlighting is lexical. The first suggestion line can appear inline, with full text in the side panel. No interactive PTY, LSP, autonomous agent, extension host or performance guarantees yet.

## Contributing

Run `cargo fmt --check`, `cargo test --locked` and `cargo build --locked`. Tests use local temporary files, Git, a loopback mock HTTP server and a headless egui frame. CI is configured for Linux, Windows and macOS. Include OS, Rust version and reproduction steps with bug reports. Remove private code and credentials.

The UI and document state live in src/main.rs, Git and AI adapters in src/ai.rs, and syntax colors in src/theme.rs. Next priorities are large-file rendering, language servers and platform testing.
