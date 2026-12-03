use std::{cmp::Reverse, collections::BTreeMap, path::PathBuf};

use aidlc_project_reader::{
    activity::{Action, Activity, Entry, Source},
    catalog::Catalog,
};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Ui};

use crate::theme::{ACCENT, AMBER, CANVAS, ClickableResponse, table_header};

use egui_extras::{Column, TableBuilder};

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
                            .inner_margin(Margin::symmetric(18, 12))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{name} / Activity"))
                                        .size(22.0)
                                        .strong(),
                                );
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
                                        .default_open(false)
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
                                                        let state = intent.state_path(space);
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
                                ui.label(RichText::new("Event log").size(23.0).strong());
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
                                    selected =
                                        event_table(ui, &matches[..limit.min(matches.len())])
                                            .or(selected.take());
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
    ui.label(RichText::new(format!("{value} {label}")).monospace().weak());
}

fn event_table(ui: &mut Ui, entries: &[&Entry]) -> Option<PathBuf> {
    let mut selected = None;
    TableBuilder::new(ui)
        .striped(true)
        .vscroll(false)
        .column(Column::exact(153.0))
        .column(Column::initial(108.0).resizable(true).clip(true))
        .column(Column::remainder().clip(true))
        .column(Column::exact(58.0))
        .column(Column::exact(105.0))
        .header(24.0, |mut row| {
            for title in ["Time (UTC)", "Actor", "Action", "Source", "Record"] {
                row.col(|ui| table_header(ui, title));
            }
        })
        .body(|mut body| {
            for entry in entries {
                body.row(25.0, |mut row| {
                    row.col(|ui| {
                        ui.label(
                            RichText::new(entry.date.format("%Y-%m-%d %H:%M:%S").to_string())
                                .monospace()
                                .size(12.0),
                        );
                    });
                    row.col(|ui| {
                        let actor = entry.actor.as_deref().unwrap_or("Unrecorded");
                        let attribution = entry.committer.as_ref().map_or_else(
                            || actor.to_owned(),
                            |c| format!("{actor}\nCommitted by {c}"),
                        );
                        ui.add(egui::Label::new(actor).truncate())
                            .on_hover_text(attribution);
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(&entry.title).truncate())
                            .on_hover_ui(|ui| {
                                ui.strong(&entry.title);
                                ui.monospace(&entry.event);
                                for text in
                                    [&entry.space, &entry.intent, &entry.stage, &entry.detail]
                                        .into_iter()
                                        .flatten()
                                {
                                    ui.label(text);
                                }
                            });
                    });
                    row.col(|ui| {
                        ui.colored_label(
                            if entry.source == Source::Git {
                                AMBER
                            } else {
                                ACCENT
                            },
                            entry.source.label(),
                        );
                    });
                    row.col(|ui| {
                        ui.horizontal(|ui| {
                            if let Some(commit) = &entry.commit
                                && ui
                                    .small_button(
                                        RichText::new(commit.get(..9).unwrap_or(commit))
                                            .monospace(),
                                    )
                                    .with_pointer()
                                    .on_hover_text("Copy full commit ID")
                                    .clicked()
                            {
                                ui.ctx().copy_text(commit.clone());
                            }
                            for (label, path) in
                                [("File", &entry.artifact_path), ("Audit", &entry.audit_path)]
                            {
                                if let Some(path) = path
                                    && ui
                                        .small_button(label)
                                        .with_pointer()
                                        .on_hover_text(path.display().to_string())
                                        .clicked()
                                {
                                    selected = Some(path.clone());
                                }
                            }
                        });
                    });
                });
            }
        });
    selected
}
