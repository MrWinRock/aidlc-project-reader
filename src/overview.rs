use std::{cmp::Reverse, collections::BTreeMap, path::PathBuf};

use aidlc_project_reader::{
    activity::{Action, Activity, Entry, Source},
    catalog::Catalog,
};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Ui};

use crate::theme::{ACCENT, AMBER, CANVAS, ClickableResponse, PANEL};

const PAGE_SIZE: usize = 45;

#[derive(Default)]
pub struct Overview {
    contributor: Option<String>,
    action: Option<Action>,
    query: String,
    page: usize,
}

impl Overview {
    pub fn show(
        &mut self,
        context: &egui::Context,
        catalog: &Catalog,
        activity: Option<&Activity>,
        name: &str,
    ) -> Option<PathBuf> {
        let mut selected = None;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(CANVAS))
            .show(context, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false; 2])
                    .id_salt(catalog.root())
                    .show(ui, |ui| {
                        Frame::new()
                            .inner_margin(Margin::symmetric(30, 22))
                            .show(ui, |ui| {
                                ui.label(RichText::new(name).size(32.0).strong());
                                ui.add_space(6.0);
                                let intents = catalog
                                    .spaces
                                    .iter()
                                    .flat_map(|space| &space.intents)
                                    .count();
                                let Some(activity) = activity else {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label("Loading project activity…");
                                    });
                                    return;
                                };

                                let mut people = BTreeMap::new();
                                for entry in &activity.entries {
                                    for name in entry.actors() {
                                        *people.entry(name).or_insert(0usize) += 1;
                                    }
                                }
                                let commits = activity
                                    .entries
                                    .iter()
                                    .filter(|entry| entry.source == Source::Git)
                                    .count();
                                ui.horizontal_wrapped(|ui| {
                                    metric(ui, commits, "Git commits");
                                    metric(ui, activity.entries.len() - commits, "AI-DLC events");
                                    metric(ui, people.len(), "People and agents");
                                    metric(ui, intents, "Workflow intents");
                                });
                                if let Some(note) = &activity.git_note {
                                    ui.weak(note);
                                }
                                if activity.skipped_audits > 0 {
                                    ui.weak(format!(
                                        "{} audit files could not be read.",
                                        activity.skipped_audits
                                    ));
                                }
                                if !people.is_empty() {
                                    let mut ranked: Vec<_> = people.iter().collect();
                                    ranked.sort_by_key(|(name, count)| (Reverse(**count), **name));
                                    ui.add_space(8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.strong("Top contributors");
                                        for (&name, &count) in ranked.into_iter().take(6) {
                                            let chosen = self.contributor.as_deref() == Some(name);
                                            if ui
                                                .selectable_label(
                                                    chosen,
                                                    format!("{name} · {count}"),
                                                )
                                                .with_pointer()
                                                .clicked()
                                            {
                                                self.contributor =
                                                    (!chosen).then(|| name.to_owned());
                                                self.page = 0;
                                            }
                                        }
                                    });
                                }

                                if intents > 0 {
                                    ui.add_space(10.0);
                                    egui::CollapsingHeader::new("Workflow status")
                                        .default_open(true)
                                        .show(ui, |ui| {
                                            for space in &catalog.spaces {
                                                for intent in &space.intents {
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.strong(&intent.name);
                                                        let active = if intent.active {
                                                            " · active"
                                                        } else {
                                                            ""
                                                        };
                                                        ui.weak(format!(
                                                            "{} · {}{}",
                                                            space.name,
                                                            intent
                                                                .status
                                                                .as_deref()
                                                                .unwrap_or("Status unrecorded"),
                                                            active
                                                        ));
                                                        let state = space
                                                            .path
                                                            .join("intents")
                                                            .join(&intent.id)
                                                            .join("aidlc-state.md");
                                                        if catalog.find(&state).is_some()
                                                            && ui
                                                                .small_button("View workflow state")
                                                                .with_pointer()
                                                                .clicked()
                                                        {
                                                            selected = Some(state);
                                                        }
                                                    });
                                                }
                                            }
                                        })
                                        .header_response
                                        .with_pointer();
                                }

                                ui.add_space(18.0);
                                ui.label(RichText::new("Activity timeline").size(23.0).strong());
                                ui.add_space(3.0);
                                self.filters(ui, &people);
                                ui.separator();
                                let query = self.query.trim().to_lowercase();
                                let matches: Vec<_> = activity
                                    .entries
                                    .iter()
                                    .filter(|entry| self.includes(entry, &query))
                                    .collect();
                                if matches.is_empty() {
                                    ui.add_space(6.0);
                                    ui.weak(if activity.entries.is_empty() {
                                        "No project activity has been recorded yet."
                                    } else {
                                        "No activity matches these filters."
                                    });
                                } else {
                                    let limit = PAGE_SIZE.saturating_mul(self.page + 1);
                                    let mut day = None;
                                    for entry in matches.iter().take(limit) {
                                        let date = entry.date.date_naive();
                                        if day != Some(date) {
                                            ui.add_space(8.0);
                                            ui.label(
                                                RichText::new(date.format("%d %B %Y").to_string())
                                                    .color(ACCENT)
                                                    .strong(),
                                            );
                                            day = Some(date);
                                        }
                                        if let Some(path) = timeline_row(ui, entry) {
                                            selected = Some(path);
                                        }
                                    }
                                    if matches.len() > limit
                                        && ui
                                            .button(format!(
                                                "Show more activity ({} remaining)",
                                                matches.len() - limit
                                            ))
                                            .with_pointer()
                                            .clicked()
                                    {
                                        self.page += 1;
                                    }
                                }
                            });
                    });
            });
        selected
    }

    fn filters(&mut self, ui: &mut Ui, people: &BTreeMap<&str, usize>) {
        let previous_action = self.action;
        let previous_contributor = self.contributor.clone();
        let mut query_changed = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("activity_contributors")
                .width(175.0)
                .truncate()
                .height(310.0)
                .selected_text(self.contributor.as_deref().unwrap_or("All contributors"))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.contributor, None, "All contributors")
                        .with_pointer();
                    for (&name, &count) in people {
                        ui.selectable_value(
                            &mut self.contributor,
                            Some(name.to_owned()),
                            format!("{name} ({count})"),
                        )
                        .with_pointer();
                    }
                })
                .response
                .with_pointer();
            egui::ComboBox::from_id_salt("activity_actions")
                .width(170.0)
                .selected_text(self.action.map_or("Key activity", Action::label))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.action, None, "Key activity")
                        .with_pointer();
                    for action in Action::ALL {
                        ui.selectable_value(&mut self.action, Some(action), action.label())
                            .with_pointer();
                    }
                })
                .response
                .with_pointer();
            query_changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Search activity…")
                        .desired_width(205.0),
                )
                .changed();
        });
        if query_changed
            || previous_action != self.action
            || previous_contributor != self.contributor
        {
            self.page = 0;
        }
    }

    fn includes(&self, entry: &Entry, query: &str) -> bool {
        let action_matches = self
            .action
            .map_or(entry.action != Action::Technical, |action| {
                entry.action == action
            });
        let person_matches = self
            .contributor
            .as_deref()
            .is_none_or(|name| entry.actors().any(|actor| actor == name));
        action_matches
            && person_matches
            && (query.is_empty()
                || [
                    Some(entry.title.as_str()),
                    Some(entry.event.as_str()),
                    entry.space.as_deref(),
                    entry.intent.as_deref(),
                    entry.stage.as_deref(),
                    entry.detail.as_deref(),
                    entry.commit.as_deref(),
                ]
                .into_iter()
                .flatten()
                .chain(entry.actors())
                .any(|text| text.to_lowercase().contains(query)))
    }
}

fn metric(ui: &mut Ui, value: usize, label: &str) {
    Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(13, 8))
        .corner_radius(5.0)
        .show(ui, |ui| {
            ui.set_min_width(110.0);
            ui.label(RichText::new(value.to_string()).size(22.0).strong());
            ui.label(label);
        });
}

fn timeline_row(ui: &mut Ui, entry: &Entry) -> Option<PathBuf> {
    let mut selected = None;
    Frame::new()
        .inner_margin(Margin::symmetric(5, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(entry.date.format("%H:%M:%S UTC").to_string())
                        .size(12.0)
                        .monospace()
                        .weak(),
                );
                let tint = if entry.source == Source::Git {
                    AMBER
                } else {
                    ACCENT
                };
                ui.label(
                    RichText::new(entry.source.label())
                        .small()
                        .strong()
                        .color(tint),
                );
                ui.strong(&entry.title).on_hover_text(&entry.event);
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(entry.actor.as_deref().unwrap_or("Actor unrecorded"));
                if let Some(committer) = &entry.committer
                    && Some(committer) != entry.actor.as_ref()
                {
                    ui.weak(format!("committed by {committer}"));
                }
                for label in [&entry.space, &entry.intent, &entry.stage]
                    .into_iter()
                    .flatten()
                {
                    ui.weak(format!("· {label}"));
                }
                if let Some(commit) = &entry.commit {
                    let short = commit.get(..9).unwrap_or(commit);
                    if ui
                        .small_button(RichText::new(short).monospace())
                        .with_pointer()
                        .on_hover_text("Copy full commit ID")
                        .clicked()
                    {
                        ui.ctx().copy_text(commit.clone());
                    }
                }
            });
            if let Some(detail) = &entry.detail {
                ui.weak(detail);
            }
            if entry.audit_path.is_some() {
                ui.horizontal_wrapped(|ui| {
                    if let Some(path) = &entry.artifact_path
                        && ui.small_button("Open artifact").with_pointer().clicked()
                    {
                        selected = Some(path.clone());
                    }
                    if let Some(path) = &entry.audit_path
                        && ui.small_button("Open audit log").with_pointer().clicked()
                    {
                        selected = Some(path.clone());
                    }
                });
            }
        });
    ui.separator();
    selected
}
