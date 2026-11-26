# AI-DLC Project Reader

## Design

Build a local desktop reader for people who run AI-DLC. They add project folders and browse workflow documentation without changing their checkouts. The same Rust application targets Windows, macOS, and Linux.

## Approaches

Tauri would provide browser-quality document rendering through a web interface. The selected approach uses egui and eframe so the reader and interface are both Rust. Use egui_commonmark for formatted Markdown and rfd for native folder selection.

## Reader behavior

- Remember user-selected project folders in the app's local settings. Ship with an empty project list. The three supplied projects are verification inputs.
- Discover current `aidlc/spaces` artifacts and legacy `aidlc-docs` output. Group current artifacts by space, intent, phase, and stage. Show space memory and code knowledge where present. Use the active cursors and the intent registry as optional display metadata. A missing or incomplete registry should still allow directory discovery.
- Browse and filter artifact names and paths, refresh after a workflow writes new output, and switch between rendered Markdown and source. Show JSON and plain text in the same reading pane.
- Only read supported files from known AI-DLC output directories. Skip hidden engine directories, runtime state, and links to other filesystem locations. Display document content locally without loading embedded resources or launching document commands.
- Make the app buildable on all three desktop platforms. Verify the actual Windows app and publish build instructions and a cross-platform CI configuration.
