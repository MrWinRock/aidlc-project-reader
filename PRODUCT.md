# Product

<!-- impeccable:product-schema 1 -->

## Users

Software developers who use AI-DLC and need to see where work stands across local projects. On opening a project, their first questions are which stage is current and whether it needs approval.

## Product Purpose

The reader turns local AI-DLC outputs and Git history into project views that link back to recorded evidence. Users can also open and search the original artifacts.

## Operating Context

Native Rust desktop application with egui on Windows, macOS, and Linux. Each user selects their own project folders. The app stores the list in local settings and reads project files and Git history locally. Project operations are read-only.

## Capabilities and Constraints

- AI-DLC spaces, intents, stages, approvals, work units, and artifacts supply the workflow vocabulary.
- Current and legacy AI-DLC layouts, incomplete project records, and Git-only activity in AI-DLC workspaces are expected inputs.
- Attribution comes from recorded audit or commit fields.
- The artifact reader displays Markdown, JSON, and text, including Thai.

## Evidence on Hand

The application has been checked against a memory-only project, an in-flight Classic workflow with Units, and a completed Express workflow with deployment records.

## Product Principles

- Show the current stage and approvals before historical activity.
- Link summaries to the local record that supports them.
- Represent partial AI-DLC output and unknown status accurately.
