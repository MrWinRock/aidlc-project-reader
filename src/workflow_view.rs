use std::path::PathBuf;

use aidlc_project_reader::{
    catalog::{Catalog, Document},
    workflow::{Phase, StageState, Workflow, WorkflowState},
};
use eframe::egui::{self, Align, Color32, Frame, Layout, Margin, RichText, ScrollArea, Stroke, Ui};

use crate::{
    navigation::{artifact_path, document_title},
    theme::{
        ACCENT, AMBER, CANVAS, CHROME, ClickableResponse, GREEN, MUTED, PANEL, RED, RULE,
        table_header,
    },
};

use egui_extras::{Column, TableBuilder};

#[derive(Default)]
pub struct WorkflowView {
    intent: Option<PathBuf>,
    phase: Option<Phase>,
    show_outside_plan: bool,
}

impl WorkflowView {
    pub fn show(
        &mut self,
        context: &egui::Context,
        catalog: &Catalog,
        workflows: &[Workflow],
        project: &str,
    ) -> Option<PathBuf> {
        let mut destination = None;
        egui::CentralPanel::default().frame(Frame::new().fill(CANVAS)).show(context, |ui| {
            ScrollArea::vertical().id_salt(("workflow", catalog.root())).auto_shrink([false; 2]).show(ui, |ui| {
                Frame::new().inner_margin(Margin::symmetric(18, 12)).show(ui, |ui| {
                    ui.label(RichText::new(format!("{project} / Workflow")).size(22.0).strong());
                    let workflow = workflows.iter().find(|item| self.intent.as_ref() == Some(&item.root))
                        .or_else(|| workflows.iter().find(|item| item.active)).or_else(|| workflows.first());
                    let Some(workflow) = workflow else {
                        ui.add_space(12.0);
                        ui.heading("No workflow intent recorded");
                        ui.weak("Open Activity for Git history or Artifacts for this workspace’s AI-DLC files.");
                        destination = workspace_evidence(ui, catalog, None);
                        return;
                    };

                    ui.horizontal_wrapped(|ui| {
                        ui.weak(workflow.space.as_deref().unwrap_or("Legacy"));
                        egui::ComboBox::from_id_salt("workflow_intent").width(240.0).truncate().selected_text(&workflow.name).show_ui(ui, |ui| {
                            for item in workflows {
                                let label = match &item.space {
                                    Some(space) if workflows.len() > 1 => format!("{space} / {}", item.name),
                                    _ => item.name.clone(),
                                };
                                if ui.selectable_label(item.root == workflow.root, label).with_pointer().clicked() {
                                    self.intent = Some(item.root.clone());
                                    self.phase = None;
                                }
                            }
                        }).response.with_pointer();
                        if let Some(state) = &workflow.state {
                            ui.label(RichText::new(format!("Units: {}", state.units.len())).monospace().strong().color(ACCENT));
                        }
                        if let Some(status) = &workflow.registry_status {
                            ui.label(RichText::new(status).small().monospace().weak());
                        }
                    });
                    ui.add_space(12.0);

                    let Some(state) = workflow.state.as_ref().filter(|state| state.has_progress()) else {
                        let (records, approvals) = split(ui, 0.63, |ui| {
                            pane(ui, PANEL, |ui| {
                                ui.heading("Workflow state unavailable");
                                ui.weak("Refresh after AI-DLC writes this intent’s state file.");
                                ui.add_space(10.0);
                                let links = evidence(ui, catalog, workflow);
                                workspace_evidence(ui, catalog, workflow.space.as_deref()).or(links)
                            })
                        }, |ui| approvals(ui, catalog, workflows));
                        destination = approvals.or(records);
                        return;
                    };

                    let (stage_link, approval_link) = split(ui, 0.63,
                        |ui| headline(ui, catalog, workflow, state),
                        |ui| approvals(ui, catalog, workflows));
                    destination = approval_link.or(stage_link);

                    ui.add_space(17.0);
                    ui.label(RichText::new("Lifecycle").size(17.0).strong());
                    let phase = self.phase.or(state.current_phase).or_else(|| state.stages.first().map(|stage| stage.phase)).unwrap_or(Phase::Initialization);
                    phase_strip(ui, state, phase, &mut self.phase);
                    ui.add_space(16.0);

                    let stage_link = stage_list(ui, catalog, workflow, state, phase, &mut self.show_outside_plan);
                    ui.add_space(8.0);
                    let detail_link = details(ui, catalog, workflow, state);
                    destination = detail_link.or(stage_link).or(destination.take());
                });
            });
        });
        destination
    }
}

fn split<A, B>(
    ui: &mut Ui,
    portion: f32,
    left: impl FnOnce(&mut Ui) -> A,
    right: impl FnOnce(&mut Ui) -> B,
) -> (A, B) {
    if ui.available_width() < 860.0 {
        let left = left(ui);
        ui.add_space(10.0);
        return (left, right(ui));
    }
    let width = ui.available_width() - ui.spacing().item_spacing.x;
    ui.horizontal_top(|ui| {
        let layout = Layout::top_down(Align::Min);
        let left = ui
            .allocate_ui_with_layout(egui::vec2(width * portion, 0.0), layout, left)
            .inner;
        let right = ui
            .allocate_ui_with_layout(egui::vec2(width * (1.0 - portion), 0.0), layout, right)
            .inner;
        (left, right)
    })
    .inner
}

fn pane<R>(ui: &mut Ui, fill: Color32, body: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, RULE))
        .corner_radius(2.0)
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            body(ui)
        })
        .inner
}

fn headline(
    ui: &mut Ui,
    catalog: &Catalog,
    workflow: &Workflow,
    state: &WorkflowState,
) -> Option<PathBuf> {
    pane(ui, PANEL, |ui| {
        ui.label(
            RichText::new(if state.is_complete() {
                "Last recorded stage"
            } else {
                "Current stage"
            })
            .size(15.0)
            .strong(),
        );
        ui.label(
            RichText::new(
                state
                    .current_stage
                    .as_deref()
                    .map_or_else(|| "Stage unrecorded".to_owned(), label),
            )
            .size(21.0)
            .strong(),
        );
        ui.horizontal_wrapped(|ui| {
            if let Some(phase) = state.current_phase {
                ui.label(phase.label());
            }
            if let Some(status) = &state.status {
                let color = if state.is_complete() {
                    GREEN
                } else if state.has_named_pending_stage() {
                    AMBER
                } else {
                    ACCENT
                };
                ui.label(
                    RichText::new(format!("Workflow · {status}"))
                        .color(color)
                        .strong(),
                );
            }
            if state.is_complete()
                && let Some(stage) = state
                    .stages
                    .iter()
                    .find(|stage| Some(stage.id.as_str()) == state.current_stage.as_deref())
            {
                ui.weak(format!("Stage · {}", stage.state.label()));
            }
            if let Some(profile) = state
                .settings
                .get("Scope")
                .or_else(|| state.settings.get("Workflow Profile"))
            {
                ui.label(RichText::new(profile).small().monospace().weak());
            }
        });
        if let Some(next) = &state.next_stage {
            ui.weak(format!("Next recorded stage · {}", label(next)));
        }
        ui.horizontal_wrapped(|ui| {
            let artifacts: Vec<_> = state
                .current_stage
                .as_deref()
                .into_iter()
                .flat_map(|stage| workflow.stage_documents(catalog, stage))
                .collect();
            let artifact = document_menu(
                ui,
                if state.is_complete() {
                    "Last stage artifacts"
                } else {
                    "Current stage artifacts"
                },
                &artifacts,
            );
            if let Some(path) = &workflow.state_document
                && ui
                    .small_button("Open state record")
                    .with_pointer()
                    .clicked()
            {
                return Some(path.clone());
            }
            artifact
        })
        .inner
    })
}

fn approvals(ui: &mut Ui, catalog: &Catalog, workflows: &[Workflow]) -> Option<PathBuf> {
    pane(ui, CHROME, |ui| {
        ui.label(RichText::new("Pending approvals").size(17.0).strong());
        let mut pending = 0;
        let mut incomplete = 0;
        let mut selected = None;
        for workflow in workflows {
            if workflow.registry_status.as_deref() == Some("archived") {
                continue;
            }
            let Some(state) = workflow.state.as_ref().filter(|state| state.has_progress()) else {
                incomplete += 1;
                continue;
            };
            if state.is_complete() {
                continue;
            }
            for stage in state.pending_stages() {
                pending += 1;
                let artifacts: Vec<_> = workflow.stage_documents(catalog, &stage.id).collect();
                let title = format!("Stage · {}", label(&stage.id));
                selected = approval_row(ui, workflow, &title, &artifacts).or(selected);
            }
            if state.pending_stages().next().is_none()
                && state.has_named_pending_stage()
                && let Some(stage) = &state.current_stage
            {
                pending += 1;
                let artifacts: Vec<_> = workflow.stage_documents(catalog, stage).collect();
                let title = format!("Stage · {}", label(stage));
                selected = approval_row(ui, workflow, &title, &artifacts).or(selected);
            }
            for unit in state.pending_units() {
                pending += 1;
                let title = format!("Unit · {}", unit.id);
                selected = approval_row(ui, workflow, &title, &[]).or(selected);
            }
        }
        if pending == 0 {
            ui.label(
                RichText::new("No open approvals recorded")
                    .size(15.0)
                    .color(if incomplete == 0 { GREEN } else { MUTED }),
            );
        }
        if incomplete > 0 {
            ui.weak(format!(
                "State unavailable for {incomplete} intent{}.",
                if incomplete == 1 { "" } else { "s" }
            ));
        }
        selected
    })
}

fn approval_row(
    ui: &mut Ui,
    workflow: &Workflow,
    title: &str,
    artifacts: &[&Document],
) -> Option<PathBuf> {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(title).strong().color(AMBER));
        ui.weak(&workflow.name);
        let opened = document_menu(ui, "Review artifacts", artifacts);
        if let Some(path) = &workflow.state_document
            && ui.small_button("View state").with_pointer().clicked()
        {
            return Some(path.clone());
        }
        opened
    })
    .inner
}

fn phase_strip(ui: &mut Ui, state: &WorkflowState, selected: Phase, choice: &mut Option<Phase>) {
    ui.columns(5, |columns| {
        for (ui, phase) in columns.iter_mut().zip(Phase::ALL) {
            let status = state
                .phases
                .get(&phase)
                .map(String::as_str)
                .unwrap_or("Unrecorded");
            let tint = match status.to_ascii_lowercase().as_str() {
                "active" | "running" => ACCENT,
                "complete" | "completed" | "verified" => GREEN,
                _ => MUTED,
            };
            let response = ui
                .add_sized(
                    [ui.available_width(), 27.0],
                    egui::Button::selectable(selected == phase, phase.label()),
                )
                .with_pointer();
            if response.clicked() {
                *choice = Some(phase);
            }
            ui.label(RichText::new(status).size(12.0).color(tint));
            if phase == Phase::Construction {
                let count = state.units.len();
                let noun = if count == 1 { "unit" } else { "units" };
                ui.small(format!("{count} recorded {noun}"));
            }
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
            ui.painter().rect_filled(
                rect,
                0.0,
                if state.current_phase == Some(phase) {
                    ACCENT
                } else {
                    RULE
                },
            );
        }
    });
}

fn stage_list(
    ui: &mut Ui,
    catalog: &Catalog,
    workflow: &Workflow,
    state: &WorkflowState,
    phase: Phase,
    show_outside_plan: &mut bool,
) -> Option<PathBuf> {
    pane(ui, CHROME, |ui| {
        ui.label(
            RichText::new(format!("{} stages", phase.label()))
                .size(17.0)
                .strong(),
        );
        ui.checkbox(show_outside_plan, "Show stages outside the plan")
            .with_pointer();
        let mut selected = None;
        let stages: Vec<_> = state
            .stages
            .iter()
            .filter(|stage| {
                stage.phase == phase
                    && (*show_outside_plan || stage.state != StageState::OutsidePlan)
            })
            .collect();
        if stages.is_empty() {
            ui.weak("No stages in the recorded plan for this phase.");
            return None;
        }
        TableBuilder::new(ui)
            .striped(true)
            .vscroll(false)
            .column(Column::remainder().clip(true))
            .column(Column::exact(125.0))
            .column(Column::exact(100.0))
            .column(Column::exact(120.0))
            .header(24.0, |mut row| {
                for title in ["Stage", "Status", "Approval", "Record"] {
                    row.col(|ui| table_header(ui, title));
                }
            })
            .body(|mut body| {
                for stage in stages {
                    body.row(26.0, |mut row| {
                        let current = state.current_stage.as_deref() == Some(&stage.id);
                        row.set_selected(current);
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&stage.id).monospace()).truncate(),
                            )
                            .on_hover_text(label(&stage.id));
                        });
                        row.col(|ui| status(ui, stage.state));
                        row.col(|ui| {
                            if !state.is_complete()
                                && (stage.state == StageState::AwaitingApproval
                                    || (current && state.has_named_pending_stage()))
                            {
                                ui.colored_label(AMBER, "Pending");
                            } else {
                                ui.weak("—");
                            }
                        });
                        row.col(|ui| {
                            let docs: Vec<_> =
                                workflow.stage_documents(catalog, &stage.id).collect();
                            if docs.is_empty() {
                                if let Some(path) = &workflow.state_document
                                    && ui.small_button("State record").with_pointer().clicked()
                                {
                                    selected = Some(path.clone());
                                }
                            } else {
                                selected =
                                    document_menu(ui, "Artifacts", &docs).or(selected.take());
                            }
                        });
                    });
                }
            });
        selected
    })
}

fn status(ui: &mut Ui, state: StageState) {
    let tint = match state {
        StageState::AwaitingApproval => AMBER,
        StageState::InProgress => ACCENT,
        StageState::Completed => GREEN,
        StageState::Revising => RED,
        _ => MUTED,
    };
    ui.label(RichText::new(state.label()).size(12.0).color(tint));
}

fn details(
    ui: &mut Ui,
    catalog: &Catalog,
    workflow: &Workflow,
    state: &WorkflowState,
) -> Option<PathBuf> {
    pane(ui, CHROME, |ui| {
        let mut selected = None;
        if !state.units.is_empty() {
            ui.label(
                RichText::new(format!("Work units ({})", state.units.len()))
                    .size(17.0)
                    .strong(),
            );
            for unit in &state.units {
                egui::CollapsingHeader::new(RichText::new(&unit.id).monospace().strong())
                    .id_salt((&workflow.root, &unit.id))
                    .default_open(unit.awaiting())
                    .show(ui, |ui| {
                        ui.weak(unit.owner.as_deref().unwrap_or("Unassigned"));
                        for (name, state) in &unit.checks {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(label(name));
                                status(ui, *state);
                            });
                        }
                        let docs: Vec<_> = workflow.stage_documents(catalog, &unit.id).collect();
                        selected = document_menu(ui, "Unit artifacts", &docs).or(selected.take());
                    })
                    .header_response
                    .with_pointer();
                ui.horizontal_wrapped(|ui| {
                    ui.weak(unit.owner.as_deref().unwrap_or("Unassigned"));
                    if let Some(gate) = unit.gate() {
                        ui.weak("Gate");
                        status(ui, gate);
                    }
                });
            }
            ui.add_space(12.0);
        }
        selected = evidence(ui, catalog, workflow).or(selected);
        selected = workspace_evidence(ui, catalog, workflow.space.as_deref()).or(selected);
        if !state.settings.is_empty() {
            ui.add_space(8.0);
            egui::CollapsingHeader::new("Workflow configuration")
                .show(ui, |ui| {
                    for (key, value) in &state.settings {
                        ui.horizontal_wrapped(|ui| {
                            ui.weak(key);
                            ui.label(value);
                        });
                    }
                })
                .header_response
                .with_pointer();
        }
        selected
    })
}

fn evidence(ui: &mut Ui, catalog: &Catalog, workflow: &Workflow) -> Option<PathBuf> {
    ui.label(RichText::new("Workflow evidence").size(17.0).strong());
    let docs: Vec<_> = workflow.documents(catalog).collect();
    let groups = [
        (
            "Unit plans and dependencies",
            matches_evidence(&docs, &["units-generation", "delivery-planning"]),
        ),
        (
            "Verification and tests",
            matches_evidence(
                &docs,
                &[
                    "verification",
                    "test-results.md",
                    "build-and-test-summary.md",
                    "smoke-test-results.md",
                    "health-check-report.md",
                ],
            ),
        ),
        (
            "Traceability",
            matches_evidence(&docs, &["traceability.json", "cross-unit-traceability.md"]),
        ),
        (
            "Deployment and operations",
            matches_evidence(&docs, &["operation", "operations"]),
        ),
    ];
    if groups.iter().all(|(_, docs)| docs.is_empty()) {
        ui.weak("Supporting records appear here as AI-DLC writes them.");
    }
    evidence_groups(ui, groups)
}

fn matches_evidence<'a>(docs: &[&'a Document], terms: &[&str]) -> Vec<&'a Document> {
    docs.iter()
        .copied()
        .filter(|document| {
            document
                .path
                .components()
                .any(|part| terms.iter().any(|term| part.as_os_str() == *term))
        })
        .collect()
}

fn workspace_evidence(ui: &mut Ui, catalog: &Catalog, space: Option<&str>) -> Option<PathBuf> {
    let spaces: Vec<_> = catalog
        .spaces
        .iter()
        .filter(|item| space.is_none_or(|name| name == item.name))
        .collect();
    evidence_groups(
        ui,
        [
            (
                "Project memory",
                spaces.iter().flat_map(|space| &space.memory).collect(),
            ),
            (
                "Code knowledge",
                spaces
                    .iter()
                    .flat_map(|space| &space.code_knowledge)
                    .collect(),
            ),
        ],
    )
}

fn evidence_groups<const N: usize>(
    ui: &mut Ui,
    groups: [(&str, Vec<&Document>); N],
) -> Option<PathBuf> {
    let mut selected = None;
    for (name, docs) in groups.into_iter().filter(|(_, docs)| !docs.is_empty()) {
        egui::CollapsingHeader::new(format!("{name} ({})", docs.len()))
            .id_salt(name)
            .show(ui, |ui| {
                if let Some(path) = document_links(ui, &docs) {
                    selected = Some(path);
                }
            })
            .header_response
            .with_pointer();
    }
    selected
}

fn document_menu(ui: &mut Ui, title: &str, docs: &[&Document]) -> Option<PathBuf> {
    if docs.is_empty() {
        return None;
    }
    let mut selected = None;
    ui.menu_button(format!("{title} ({})", docs.len()), |ui| {
        ScrollArea::vertical().max_height(290.0).show(ui, |ui| {
            if let Some(path) = document_links(ui, docs) {
                selected = Some(path);
                ui.close();
            }
        });
    })
    .response
    .with_pointer();
    selected
}

fn document_links(ui: &mut Ui, docs: &[&Document]) -> Option<PathBuf> {
    let mut selected = None;
    for document in docs {
        if ui
            .small_button(document_title(document))
            .with_pointer()
            .on_hover_text(artifact_path(&document.path))
            .clicked()
        {
            selected = Some(document.path.clone());
        }
    }
    selected
}

fn label(id: &str) -> String {
    let words: Vec<_> = id
        .split(['-', '_', ' '])
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(index, word)| match word {
            "nfr" | "ci" | "api" => word.to_uppercase(),
            _ if index == 0 => {
                let mut letters = word.chars();
                format!(
                    "{}{}",
                    letters.next().unwrap_or_default().to_uppercase(),
                    letters.as_str()
                )
            }
            _ => word.to_owned(),
        })
        .collect();
    words.join(" ")
}

pub fn show_guide(context: &egui::Context) {
    const DOCS: &str = "https://awslabs.github.io/aidlc-workflows/";
    let sections = [
        (
            "Spaces and intents",
            "A space groups workflow records and shared knowledge. An intent is a durable record for one piece of work. Select an intent in Workflow to inspect its lifecycle.",
            "guide/03-spaces-and-intents/",
        ),
        (
            "Phases, stages, and profiles",
            "Initialization, Ideation, Inception, Construction, and Operation organize the lifecycle. A workflow profile selects the planned route, depth, tests, and review settings. The Workflow tab shows the route recorded for the selected intent.",
            "guide/04-phases-and-stages/",
        ),
        (
            "Approvals and decisions",
            "AI-DLC can pause a stage or Unit for review. Workflow presents the recorded open gates and links to their evidence. Activity shows recorded approvals, requests for changes, and the actor where available.",
            "guide/07-interaction-modes/",
        ),
        (
            "Units and Construction",
            "Inception can divide work into Units and record their dependencies. Construction tracks owners, stage checks, and Unit gates when the workflow uses them. Expand a Unit in Workflow to inspect its checks.",
            "reference/04-stages/construction/",
        ),
        (
            "Verification and traceability",
            "Phase checks, test results, deployment records, and traceability files connect decisions to deliverables. Workflow groups the supporting files that exist for the selected intent.",
            "guide/14-artifacts-reference/",
        ),
        (
            "Memory, code knowledge, and learnings",
            "AI-DLC can retain project practices and write a code knowledge base from reverse engineering. The reader surfaces indexed memory and code knowledge and shows recorded learning settings in Workflow configuration.",
            "guide/08-knowledge/",
        ),
        (
            "Audit history and agents",
            "AI-DLC logs stage transitions, approvals, artifact events, and other recorded actions. Use Activity to filter that trail alongside Git commits, and open source records for context.",
            "guide/10-state-and-audit/",
        ),
    ];
    egui::CentralPanel::default()
        .frame(Frame::new().fill(CANVAS))
        .show(context, |ui| {
            ScrollArea::vertical().id_salt("guide").show(ui, |ui| {
                Frame::new()
                    .inner_margin(Margin::symmetric(18, 12))
                    .show(ui, |ui| {
                        ui.label(RichText::new("AI-DLC guide").size(22.0).strong());
                        ui.add_space(8.0);
                        let topic_width = (ui.available_width() * 0.24).min(220.0);
                        let description_width =
                            (ui.available_width() - topic_width - 120.0).min(720.0);
                        egui::Grid::new("guide_topics")
                            .striped(true)
                            .spacing([10.0, 9.0])
                            .show(ui, |ui| {
                                for title in ["Topic", "Reader reference", "Documentation"] {
                                    table_header(ui, title);
                                }
                                ui.end_row();
                                for (title, description, url) in sections {
                                    ui.vertical(|ui| {
                                        ui.set_width(topic_width);
                                        ui.strong(title);
                                    });
                                    ui.vertical(|ui| {
                                        ui.set_width(description_width);
                                        ui.label(description);
                                    });
                                    ui.hyperlink_to("AWS guide", format!("{DOCS}{url}"));
                                    ui.end_row();
                                }
                            });
                    });
            });
        });
}
