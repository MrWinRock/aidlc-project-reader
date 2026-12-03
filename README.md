# AI-DLC Project Reader

A read-only Rust desktop app for browsing [AI-DLC workflow artifacts](https://awslabs.github.io/aidlc-workflows/guide/14-artifacts-reference/) on Windows, macOS, and Linux.

## Download

Get a prebuilt archive from [GitHub Releases](https://github.com/MrWinRock/aidlc-project-reader/releases). Extract the archive and run the reader. Install Git and put it on your `PATH` to include commits in Activity.

## Use the reader

1. Open **AI-DLC Project Reader** and choose **Add project**.
2. Select the project or workspace folder that contains `aidlc`, `dlc`, or `aidlc-docs`.
3. On startup, the reader reopens your last-selected project in **Workflow**. Use the stage table to see the current stage, pending approvals, phase status, and work units. Select a phase for its stage list or open a supporting record from the stage, approval, or evidence panel.
4. Use **Activity** for the filterable event table of AI-DLC events and Git commits. Filter by contributor, action, or text.
5. Use **Artifacts** to filter project-relative paths and inspect file types and recorded stages in a table beside the preview. Open a document to read formatted Markdown, JSON, or plain text. Choose **Source** for the original Markdown or JSON. **AI-DLC Guide** explains how these features fit together and links to the upstream documentation.

For Team DLC projects, the reader discovers `dlc/intents`, follows `dlc/.local/active-intent`, and reads workflow progress from `state.json` and construction `unit.json` records. Activity includes the intent audit tables, and Artifacts includes verification logs. Both layouts can coexist in one project.

For AI-DLC projects, Workflow reads `aidlc-state.md` for lifecycle progress, Unit checks, and approval status. **Refresh** rereads the project's artifacts, state, and activity. Review actions open supporting files. Use your AI-DLC harness to submit approvals and advance the workflow.

Activity reads AI-DLC audit logs and uses Git on PATH for the latest 500 commits reachable from the selected project's local refs. It shows recorded Git authors, committers, and AI-DLC actors. The timeline uses UTC. Choose **Technical events** in the action filter to see items such as sensor and session events.

The reader also shows AI-DLC memory and code knowledge. A project with memory and no intents can be opened as soon as AI-DLC creates its workspace. The reader saves the project list in its local app settings. **Forget project** removes the entry from that list. The project files are opened read-only.

The reader scans `aidlc/spaces/<space>/intents`, `memory`, `codekb`, `audit`, and the legacy `aidlc-docs` folder. It supports UTF-8 Markdown, JSON, and text files up to 4 MiB each. Previews are text-only, and relative links to indexed artifacts open inside the reader.

## Build from source

Install stable Rust 1.92 or later and your platform's native toolchain.

| Platform | Prerequisites |
| --- | --- |
| Windows | Visual Studio Build Tools with Desktop development with C++ and a Windows SDK for the default MSVC target |
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Linux | A desktop session with OpenGL and X11 or Wayland. On Ubuntu or Debian, install `pkg-config libgl1-mesa-dev libxkbcommon-dev libwayland-dev libxcb1-dev libdbus-1-dev`. Folder selection uses the desktop portal or Zenity. |

```sh
cargo run --locked
```

Pass project folders on the command line to add them when the app opens:

```sh
cargo run --locked -- /path/to/project /path/to/another-project
```

Run `cargo build --locked --release` for a standalone executable in `target/release`. The [desktop build workflow](.github/workflows/desktop.yml) tests and uploads executables for its Windows, macOS, and Linux runners.

The app bundles Inter for interface text and Noto Sans Thai for Thai text in artifacts. [Inter license](assets/fonts/OFL-Inter.txt) · [Noto Sans Thai license](assets/fonts/OFL-NotoSansThai.txt)
