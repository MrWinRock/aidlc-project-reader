use std::path::Path;

use aidlc_project_reader::catalog::{Catalog, Document};
use eframe::egui::{self, RichText, Ui};

use crate::theme::{ClickableResponse, table_header};
use aidlc_project_reader::workflow::Workflow;
use egui_extras::{Column, TableBuilder};

pub fn document_title(document: &Document) -> String {
    let stem = document
        .path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    match stem.as_ref() {
        "aidlc-state" => "AI-DLC state".to_owned(),
        "api-documentation" => "API documentation".to_owned(),
        stem => heading(stem),
    }
}

pub fn project_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(path) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{path}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

pub fn artifact_path(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join(" / ")
}

pub fn browse<'a>(
    ui: &mut Ui,
    catalog: &'a Catalog,
    workflows: &[Workflow],
    query: &str,
    selected: Option<&Path>,
) -> Option<&'a Document> {
    let query = normalize_filter(query);
    let docs: Vec<_> = catalog
        .documents()
        .filter(|doc| query.is_empty() || matches_filter(doc, &query))
        .collect();
    if docs.is_empty() {
        ui.weak(if query.is_empty() {
            "No readable artifacts yet."
        } else {
            "No artifacts match your filter."
        });
        return None;
    }
    let mut chosen = None;
    TableBuilder::new(ui)
        .striped(true)
        .sense(egui::Sense::click())
        .column(Column::remainder().clip(true))
        .column(Column::exact(42.0))
        .column(Column::initial(90.0).clip(true).resizable(true))
        .header(24.0, |mut row| {
            for title in ["Path", "Type", "Stage"] {
                row.col(|ui| table_header(ui, title));
            }
        })
        .body(|body| {
            body.rows(41.0, docs.len(), |mut row| {
                let doc = docs[row.index()];
                row.set_selected(selected == Some(doc.path.as_path()));
                row.col(|ui| {
                    let path = artifact_path(&doc.path);
                    let name = doc.path.file_name().unwrap_or_default().to_string_lossy();
                    // Keep the distinguishing filename visible even in the narrow inspector.
                    if ui
                        .add(
                            egui::Button::selectable(
                                selected == Some(doc.path.as_path()),
                                RichText::new(name).monospace(),
                            )
                            .truncate(),
                        )
                        .with_pointer()
                        .on_hover_text(&path)
                        .clicked()
                    {
                        chosen = Some(doc);
                    }
                    let parent = doc.path.parent().unwrap_or(Path::new(""));
                    ui.add(
                        egui::Label::new(
                            RichText::new(parent.to_string_lossy())
                                .monospace()
                                .size(10.0)
                                .weak(),
                        )
                        .truncate(),
                    )
                    .on_hover_text(path);
                });
                row.col(|ui| {
                    ui.monospace(
                        doc.path
                            .extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_uppercase(),
                    );
                });
                row.col(|ui| {
                    let stage = workflows.iter().find_map(|workflow| {
                        let parent = doc.path.strip_prefix(&workflow.root).ok()?.parent()?;
                        workflow.state.as_ref()?.stages.iter().find(|stage| {
                            parent
                                .components()
                                .any(|part| part.as_os_str() == stage.id.as_str())
                        })
                    });
                    ui.add(egui::Label::new(stage.map_or("—", |s| s.id.as_str())).truncate());
                });
                if row
                    .response()
                    .with_pointer()
                    .on_hover_text(artifact_path(&doc.path))
                    .clicked()
                {
                    chosen = Some(doc);
                }
            })
        });
    chosen
}

fn normalize_filter(text: &str) -> String {
    text.trim()
        .replace('\\', "/")
        .replace(" / ", "/")
        .to_lowercase()
}

fn matches_filter(document: &Document, query: &str) -> bool {
    normalize_filter(&document.path.to_string_lossy()).contains(query)
        || document_title(document).to_lowercase().contains(query)
}

fn heading(name: &str) -> String {
    let mut letters = name.chars();
    let Some(first) = letters.next() else {
        return String::new();
    };
    format!(
        "{}{}",
        first.to_uppercase(),
        letters.as_str().replace(['-', '_'], " ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use aidlc_project_reader::catalog::Format;

    #[test]
    fn finds_a_document_from_a_pasted_path_or_readable_title() {
        let document = Document {
            path: Path::new("aidlc/spaces/default/intents/demo/inception/review-notes.md").into(),
            format: Format::Markdown,
        };
        for query in [
            "aidlc/spaces/default",
            r"aidlc\spaces\default",
            "Review Notes",
        ] {
            assert!(
                matches_filter(&document, &normalize_filter(query)),
                "{query}"
            );
        }
        assert!(!matches_filter(
            &document,
            &normalize_filter("construction")
        ));
    }
}
