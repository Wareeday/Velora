# Velora

[![Native checks](https://github.com/Wareeday/Velora/actions/workflows/ci.yml/badge.svg)](https://github.com/Wareeday/Velora/actions/workflows/ci.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-62d9bd)](LICENSE)

Velora is a native desktop code editor built in Rust with egui. Edit files, run a shell, inspect Python programs and review suggested changes in one workspace. The editor works offline without an account. For AI assistance, connect a local Ollama model or choose a compatible cloud provider.

![Velora showing a Rust reading list project and the English assistant](packaging/preview.png)

[Install](#install) · [Build from source](#build-from-source) · [Assistant](#assistant) · [Developer tools](#developer-tools) · [Contributing](#contributing)

## Install

Download a ready-to-run app from [GitHub Releases](https://github.com/Wareeday/Velora/releases/latest). No account or Rust installation is required.

| Platform | Download | Install |
| --- | --- | --- |
| Windows x64 | [Setup.exe](https://github.com/Wareeday/Velora/releases/latest/download/Velora-Windows-x64-Setup.exe) · [Portable ZIP](https://github.com/Wareeday/Velora/releases/latest/download/Velora-Windows.zip) | Run Setup or extract the ZIP and launch `velora.exe`. |
| macOS on Apple silicon | [Disk image](https://github.com/Wareeday/Velora/releases/latest/download/Velora-macOS-Apple-Silicon.dmg) | Open the DMG and drag Velora into Applications. |
| Fedora x86_64 | [RPM installer](https://github.com/Wareeday/Velora/releases/latest/download/Velora-Fedora-x86_64.rpm) | Open with Software and select **Install**, or run `sudo dnf install ./Velora-Fedora-x86_64.rpm` in the download folder. |
| Debian or Ubuntu x64 | [Debian package](https://github.com/Wareeday/Velora/releases/latest/download/Velora-Linux-amd64.deb) | Run `sudo apt install ./Velora-Linux-amd64.deb` in the download folder. Requires glibc 2.39 or newer. |

Windows and Fedora packages are unsigned and macOS packages are ad hoc signed without notarization. Your operating system may block launch. The release includes SHA-256 checksums.

## Build from source

Install [Rust stable and Cargo](https://rustup.rs/) and [Git](https://git-scm.com/). Windows requires the Visual Studio C++ build tools. On macOS, install the Xcode Command Line Tools. On Ubuntu, install the native development dependencies with the following command.

```sh
sudo apt install build-essential pkg-config libgl1-mesa-dev libxkbcommon-dev libwayland-dev libx11-dev
```

Clone the repository and launch the editor in its own project folder.

```sh
git clone https://github.com/Wareeday/Velora.git
cd Velora
cargo run --release --locked -- .
```

Replace the final dot with a quoted folder or file path to open another project. Cargo writes the executable to `target/release/`.

## First session

1. Choose **Open folder** and enter an absolute path to a trusted project.
2. Open a file in the sidebar or type `hello.py` in **New file** and press **+**.
3. Type `pri` at the end of a line and press **Tab** to accept the offline suggestion. Add a message inside the parentheses and save.
4. Open **Terminal** and run `python3 hello.py` on Linux or macOS, or `python hello.py` on Windows.

| Action | Windows and Linux | macOS |
| --- | --- | --- |
| Open a project folder | Ctrl+O | Cmd+O |
| Save the current file | Ctrl+S | Cmd+S |
| Count or replace literal matches | Ctrl+F | Cmd+F |
| Request a model completion | Ctrl+Space | Ctrl+Space |
| Accept or dismiss a suggestion | Tab or Esc | Tab or Esc |

## Assistant

**Code** suggests identifiers from the current file and common language snippets offline. For model completions, write a comment, move to the next line and choose **Complete code**. **Auto-complete locally** requests suggestions from Ollama after a typing pause. Cloud requests are manual.

**Agent** answers questions in English. Try “What happens when this function receives an empty list?” To change code, describe the change and choose **Plan edits**. Review the diff before selecting **Apply to buffers**. Save each changed tab separately. Velora rejects ambiguous replacements and edits based on outdated file contents. The agent cannot execute commands or save files.

### Local inference

Install [Ollama](https://ollama.com/), start the service and download the default model.

```sh
ollama pull qwen2.5-coder:1.5b
```

Select **Ollama** in the sidebar. Velora connects to the local service on port 11434. Set `VELORA_LOCAL_MODEL` before launching Velora to use another installed model. Models vary in their ability to return structured edits.

### Optional cloud inference

Set the following environment variables in the process that launches Velora, then select **Cloud**. Keep keys out of tracked files. Provider charges may apply.

| Variable | Purpose | Default |
| --- | --- | --- |
| `VELORA_API_KEY` | Bearer token | Required for cloud requests |
| `VELORA_URL` | Full HTTPS chat completions endpoint | `https://api.openai.com/v1/chat/completions` |
| `VELORA_CLOUD_MODEL` | Provider model identifier | `gpt-4o-mini` |

### What a request sends

| Action | Data sent to the selected provider |
| --- | --- |
| Code completion | Up to 6,000 characters before the cursor |
| Ask or plan edits | Prompt, filename and full active buffer, including unsaved edits. **Include all open tabs** adds every open buffer. The serialized request input is limited to 64,000 bytes. |
| Explain error | The same code context plus the debugger screen if available, otherwise the terminal screen |
| AI commit draft | The first 12,000 characters of the staged Git diff |

Review sensitive data before sending a request. Velora does not automatically redact secrets. Local mode never falls back to a cloud API. Dismissing a suggestion hides the response and cannot recall data already sent.

## Developer tools

- **Terminal** runs a persistent shell in the project directory. Enter sends a line, **Hide** keeps the session alive and **End session** stops the shell. The fixed text viewport has limited support for full-screen programs. The input field does not mask passwords.
- **Debug** starts Python's built-in debugger on a saved Python file. Use **Step**, **Next**, **Stack** and **Locals**, or enter commands such as `break 12` and `p total`. Python must be on PATH.
- **Git status** shows branch and working tree information. Stage files with Git, then use **Quick commit draft** for an offline filename-based message or **Suggest commit with AI** for a draft based on the staged diff. Review and copy the message before committing.
- **Extensions** offers six bundled snippet packs. Install a pack and select **Insert** to add its snippet at the cursor. Removing a pack disables it. The catalog does not run third-party plugin code.

### Language servers

Install the appropriate server on PATH. In **Assistant → LSP**, place the cursor on a symbol for **Inspect type** or after a dot for **Completions**. Each request starts a server and returns read-only results with a 20-second timeout.

| Language | Executable |
| --- | --- |
| Python | `pyright-langserver` from `npm install -g pyright` |
| Rust | `rust-analyzer` from `rustup component add rust-analyzer` |
| C and C++ | `clangd` |
| JavaScript and TypeScript | `typescript-language-server` from `npm install -g typescript typescript-language-server` |

## Limitations

Use trusted projects. Debugging executes project code, language servers can load project settings and shell commands run with your account permissions. The editor targets UTF-8 files up to 2 MB. Saving checks for external changes and replaces the file through a temporary file. Hard links and custom metadata may not survive replacement.

## Contributing

Run these checks before opening a pull request.

```sh
cargo fmt --check
cargo test --locked
cargo build --release --locked
```

Linux tests exercise the shell and Python debugger. With Pyright installed, run `cargo test --locked -- --include-ignored` to include live language server checks. AI protocol tests use a local mock server.

[Report a bug](https://github.com/Wareeday/Velora/issues/new) with your operating system, commit hash, reproduction steps and expected and actual behavior. Remove credentials and private code from logs.

## License

Velora is distributed under the [MIT License](LICENSE). External models and services have their own terms.
