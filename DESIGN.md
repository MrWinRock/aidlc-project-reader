---
name: AI-DLC Project Reader
description: A native desktop reader for recorded AI-DLC workflows and their evidence
colors:
  accent: "#75dbd0"
  amber: "#ffcd8b"
  green: "#8dddb7"
  red: "#ffa4b3"
  canvas: "#12171d"
  chrome: "#191f27"
  panel: "#202831"
  ink: "#efedf5"
  strong-ink: "#ffffff"
  muted: "#adbac6"
  rule: "#394652"
  control-border: "#526472"
  hover: "#293b43"
  selection: "#234c4e"
typography:
  display:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "22px"
  workflow-title:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "22px"
  headline:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "21px"
  heading:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "26px"
  title:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "17px"
  body:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "14px"
  control:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "14px"
  label:
    fontFamily: "Inter, Ubuntu Light, Noto Sans Thai"
    fontSize: "12px"
  timestamp:
    fontFamily: "Hack, Ubuntu Light, Noto Sans Thai"
    fontSize: "12px"
rounded:
  control: "2px"
  control-hover: "3px"
  popup: "6px"
  pane: "2px"
spacing:
  item-x: "7px"
  item-y: "4px"
  stack-gap: "10px"
  control-inset-x: "8px"
  control-inset-y: "3px"
components:
  button:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "3px 8px"
  button-hover:
    backgroundColor: "{colors.hover}"
    rounded: "{rounded.control-hover}"
  button-active:
    backgroundColor: "{colors.selection}"
    rounded: "{rounded.control}"
  text-field:
    backgroundColor: "{colors.canvas}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "2px 4px"
  project-tab-selected:
    backgroundColor: "{colors.selection}"
    textColor: "{colors.ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
  phase-selector:
    typography: "{typography.control}"
    height: "27px"
  stage-pane:
    backgroundColor: "{colors.panel}"
    rounded: "{rounded.pane}"
    padding: "7px 10px"
  record-pane:
    backgroundColor: "{colors.chrome}"
    rounded: "{rounded.pane}"
    padding: "7px 10px"
---

# Design System: AI-DLC Project Reader

## Overview

**Creative North Star: "Revision Sheet"**

Engineering revision sheets give the reader its graphite work surface, compact type, and ruled records. Project and stage names carry the strongest hierarchy. Small labels preserve the context around recorded status and lead to the underlying evidence.

**Key Characteristics:**

- Graphite surfaces and thin rules define groups of records.
- Teal marks interaction, selection, and current workflow state.
- Monospaced identifiers and UTC timestamps distinguish recorded values from surrounding prose.

## Colors

### Primary

- **Teal** marks interactive emphasis, links, current workflow state, and the current phase rule. Widget hover and active or focused strokes use the same accent.

### Secondary

- **Amber** marks approvals that need review and identifies Git entries in Activity.
- **Mint** marks completed or verified work and the clear approvals state when all relevant intent states are known.
- **Rose** marks stages and checks under revision.

### Neutral

- **Canvas, chrome, and panel** form three graphite surface tones. Chrome anchors the toolbar and record panes. Panel lifts the current-stage pane.
- **Ink, strong ink, and muted** distinguish body text, emphasized text, and metadata or unknown states.
- **Rule and control border** distinguish separators from interactive outlines. **Hover and selection** mark pointer feedback, keyboard focus, and persistent selection.

## Typography

The reader bundles Inter Regular for proportional text, with egui’s Ubuntu Light as a fallback. Hack renders monospaced text. Both font families include bundled Noto Sans Thai as a fallback. Egui's strong text treatment uses a stronger foreground color with the existing font face.

- **Display** uses 22 points for the Workflow and Activity titles and 21 points for the recorded stage. Standard egui headings use 26 points.
- **Sections and controls** use 17 points for Workflow section headings, 14 points for body text, 14 points for standard controls, and 12 points for workflow state labels. Activity uses 23 points for the timeline heading.
- **Recorded values** use Hack for unit IDs, paths, commit hashes, profile and registry values, and UTC timestamps. Activity timestamps use 12 points.

## Layout

Dimensions are egui logical points. The token schema expresses them as px. The project toolbar uses 16-point horizontal and 8-point vertical insets. Tabs use 18 by 7 points. The Workflow body uses 18 by 12 points, as does Activity. Shared item spacing is 7 points horizontally and 4 vertically.

At 860 points of available Workflow content width, paired panes use a 63% to 37% split after subtracting the item gap. Below 860 points, they stack with a 10-point gap in reading order. The five-phase selector retains its equal-width columns. Full-width stage and activity tables align record actions in a dedicated column. The artifact index uses a resizable split with the document preview.

## Elevation & Depth

Working panes are flat. Graphite fill steps and thin rules define the toolbar, records, and stage summary. Combo and artifact menus inherit egui's dark popup shadow.

## Shapes

Workflow panes have a 2-point corner radius, a 1-point rule, and 10-by-7-point insets. Standard egui controls have 2-point corners at rest or when active and 3-point corners on hover. The lifecycle strip uses a straight 2-point rule beneath each phase.

## Components

### Controls and search fields

Standard buttons use a panel fill, a control-colored border, and 8-by-3-point insets. Hover uses the blue-gray hover fill, a teal outline, and a hand cursor. Search and source text retain their I-beam cursor. Pressed and keyboard-focused controls use the selection fill and accent border. Search fields use the canvas fill, muted hints, and an accent focus stroke. Native combo boxes select projects and intents. The selected project and intent labels can truncate within their controls.

### Project tabs and lifecycle

Selectable project tabs use the selection fill. The lifecycle consists of five equal columns, each with a 27-point selectable button, a written state, and a rule. The filled button identifies the phase being inspected. The teal rule identifies the recorded current phase even when a different phase is selected.

### Ruled records and evidence

The current-stage pane uses panel fill and reads “Last recorded stage” for completed workflows. Approvals, stage rows, work units, and evidence use chrome. Stage states are written alongside their tints. Pending approvals stay visible when other intent records are incomplete. Missing intents and unavailable state each have explicit copy and access to any available workspace evidence. Evidence menus include a count and open the selected local artifact. Work units and evidence groups use native disclosure rows.

## Do's and Don'ts

- **Do** pair every workflow status tint with a written state.
- **Do** preserve the order of paired panes when stacking.
- **Do** keep actions for recorded evidence beside the related summary.
