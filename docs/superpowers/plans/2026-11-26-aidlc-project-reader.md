# AI-DLC Project Reader Implementation Plan

**Goal** Build a read-only, all-Rust desktop viewer for local AI-DLC artifacts.

**Architecture** A filesystem catalog discovers approved artifact areas and opens indexed paths. The egui application owns project selection and presentation. eframe saves the list of selected paths in its application settings directory.

**Tech stack** Rust, eframe, egui_commonmark, rfd, serde, and serde_json.

**Spec** [AI-DLC Project Reader](../specs/2026-11-26-aidlc-project-reader-design.md)

## Global constraints

- Source projects are read-only. Local app settings can store folder paths.
- Users select their own folders. Platform-specific paths belong in the local verification invocation.
- Build with Rust on Windows, macOS, and Linux.

## Review focus

- Unreadable or absent AI-DLC roots and incomplete registries.
- Memory-only projects and old artifact layouts.
- A filesystem link that replaces an already indexed file or directory.
- Artifacts with UTF-8 BOMs, invalid JSON, or overly large text.
- A project that gains or loses artifacts while open, including preserving the selected document on refresh when possible.

## Tasks

- [x] Add fixture tests for `Catalog::scan` and `Catalog::read` covering current and legacy output, private files, and path boundaries. Confirm they fail before implementing discovery. Then run the full test suite.
- [x] Implement `ReaderApp` to add, switch, refresh, and forget projects, filter and browse the catalog, and show Markdown, source, JSON, and plain text. Verify against the three supplied projects and launch the desktop app.
- [x] Document build and run steps. Add a build matrix for Windows, macOS, and Linux. Verify formatting, tests, Clippy, and a Windows build.
