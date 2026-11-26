use std::{collections::BTreeMap, hash::Hash, path::Path};

use aidlc_project_reader::catalog::{Catalog, Document};
use eframe::egui::{self, RichText, Ui};

use crate::theme::ClickableResponse;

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
    query: &str,
    selected: Option<&Path>,
) -> Option<&'a Document> {
    let mut chosen = None;
    if !query.trim().is_empty() {
        let query = normalize_filter(query);
        let mut matches = 0;
        for document in catalog
            .documents()
            .filter(|document| matches_filter(document, &query))
        {
            matches += 1;
            document_button(ui, document, selected, &mut chosen);
            ui.label(
                RichText::new(artifact_path(
                    document.path.parent().unwrap_or(Path::new("")),
                ))
                .small()
                .weak(),
            );
            ui.add_space(4.0);
        }
        if matches == 0 {
            ui.weak("No artifacts match your filter.");
        }
        return chosen;
    }

    for space in &catalog.spaces {
        let title = if space.active {
            format!("{}  ·  active space", space.name)
        } else {
            space.name.clone()
        };
        let space_depth = space.path.components().count();
        let space_selected = selected.is_some_and(|path| path.starts_with(&space.path));
        group(
            ui,
            &space.path,
            &title,
            space.active || space_selected,
            |ui| {
                for intent in &space.intents {
                    let title = match (intent.active, intent.status.as_deref()) {
                        (true, Some(status)) => format!("{}  ·  {} · active", intent.name, status),
                        (true, None) => format!("{}  ·  active intent", intent.name),
                        (false, Some(status)) => format!("{}  ·  {}", intent.name, status),
                        (false, None) => intent.name.clone(),
                    };
                    let path = space.path.join("intents").join(&intent.id);
                    let intent_selected =
                        selected.is_some_and(|selected| selected.starts_with(&path));
                    group(ui, &path, &title, intent.active || intent_selected, |ui| {
                        if intent.documents.is_empty() {
                            ui.weak("This intent has no artifacts yet.");
                        }
                        tree(
                            ui,
                            &intent.documents.iter().collect::<Vec<_>>(),
                            space_depth + 2,
                            selected,
                            &mut chosen,
                        );
                    });
                }
                for (name, folder, documents) in [
                    ("Memory", "memory", &space.memory),
                    ("Code knowledge", "codekb", &space.code_knowledge),
                    ("Space audit", "audit", &space.audit),
                ] {
                    if !documents.is_empty() {
                        let path = space.path.join(folder);
                        let selected_here =
                            selected.is_some_and(|selected| selected.starts_with(&path));
                        group(ui, &path, name, selected_here, |ui| {
                            tree(
                                ui,
                                &documents.iter().collect::<Vec<_>>(),
                                space_depth + 1,
                                selected,
                                &mut chosen,
                            );
                        });
                    }
                }
                if space.intents.is_empty() {
                    ui.weak("No workflow intents yet.");
                }
            },
        );
    }
    if !catalog.legacy.is_empty() {
        group(
            ui,
            "legacy",
            "Legacy artifacts",
            catalog.spaces.is_empty(),
            |ui| {
                tree(
                    ui,
                    &catalog.legacy.iter().collect::<Vec<_>>(),
                    1,
                    selected,
                    &mut chosen,
                );
            },
        );
    }
    if catalog.documents().next().is_none() {
        ui.weak("No readable artifacts yet.");
    }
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

fn tree<'a>(
    ui: &mut Ui,
    documents: &[&'a Document],
    depth: usize,
    selected: Option<&Path>,
    chosen: &mut Option<&'a Document>,
) {
    let mut folders: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for document in documents {
        let mut parts = document.path.components().skip(depth);
        if let Some(folder) = parts.next()
            && parts.next().is_some()
        {
            folders
                .entry(folder.as_os_str())
                .or_default()
                .push(*document);
        } else {
            document_button(ui, document, selected, chosen);
        }
    }

    let mut folders: Vec<_> = folders.into_iter().collect();
    folders.sort_by_key(|(name, _)| match name.to_str().unwrap_or_default() {
        "initialization" => 0,
        "ideation" => 1,
        "inception" => 2,
        "construction" => 3,
        "operation" | "operations" => 4,
        "verification" => 5,
        "audit" => 6,
        _ => 7,
    });
    for (name, files) in folders {
        let path: std::path::PathBuf = files[0].path.components().take(depth + 1).collect();
        let selected_here = selected.is_some_and(|selected| selected.starts_with(&path));
        group(
            ui,
            &path,
            &heading(&name.to_string_lossy()),
            selected_here,
            |ui| {
                tree(ui, &files, depth + 1, selected, chosen);
            },
        );
    }
}

fn group(ui: &mut Ui, id: impl Hash, title: &str, open: bool, body: impl FnOnce(&mut Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).strong())
        .id_salt(id)
        .default_open(open)
        .show(ui, body)
        .header_response
        .with_pointer();
}

fn document_button<'a>(
    ui: &mut Ui,
    document: &'a Document,
    selected: Option<&Path>,
    chosen: &mut Option<&'a Document>,
) {
    let active = selected == Some(&document.path);
    let title = document_title(document);
    let response = ui
        .add_sized(
            [ui.available_width(), 25.0],
            egui::Button::selectable(active, (title, egui::Atom::grow())).truncate(),
        )
        .with_pointer()
        .on_hover_text(artifact_path(&document.path));
    if response.clicked() {
        *chosen = Some(document);
    }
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
