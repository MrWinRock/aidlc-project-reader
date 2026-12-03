use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
};

use aidlc_project_reader::{
    activity::Activity,
    catalog::{Catalog, Document, Format},
    workflow::Workflow,
};
use eframe::egui::{self, FontId, Frame, Id, Margin, RichText, TextStyle, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use serde::{Deserialize, Serialize};

use crate::navigation::{artifact_path, browse, document_title, project_path};
use crate::overview::Overview;
use crate::theme::{ACCENT, CANVAS, CHROME, ClickableResponse, PANEL};
use crate::workflow_view::{WorkflowView, show_guide};

const SETTINGS_KEY: &str = "projects";

#[derive(Default, Deserialize, Serialize)]
struct Settings {
    folders: Vec<PathBuf>,
    current: usize,
}

struct OpenDocument {
    entry: Document,
    contents: Result<DocumentText, String>,
}

struct DocumentText {
    source: String,
    formatted_json: Option<String>,
}

#[derive(Default)]
pub struct ReaderApp {
    settings: Settings,
    catalog: Option<Arc<Catalog>>,
    document: Option<OpenDocument>,
    markdown: CommonMarkCache,
    filter: String,
    show_source: bool,
    notice: Option<String>,
    tab: ProjectTab,
    workflows: Vec<Workflow>,
    workflow_view: WorkflowView,
    overview: Overview,
    activity: Option<Activity>,
    pending_activity: Option<Receiver<Activity>>,
}

#[derive(Default, PartialEq, Eq)]
enum ProjectTab {
    #[default]
    Workflow,
    Activity,
    Artifacts,
    Guide,
}

impl ReaderApp {
    pub fn new(context: &eframe::CreationContext<'_>, folders: Vec<PathBuf>) -> Self {
        style(&context.egui_ctx);
        let settings = context
            .storage
            .and_then(|storage| eframe::get_value(storage, SETTINGS_KEY))
            .unwrap_or_default();
        let mut app = Self {
            settings,
            ..Self::default()
        };
        app.load_project(None);
        for folder in folders {
            if let Err(error) = app.add_project(&folder) {
                app.notice = Some(error);
            }
        }
        app
    }

    fn add_project(&mut self, folder: &Path) -> Result<(), String> {
        let report = |error| format!("Could not open {}. {error}", project_path(folder));
        let catalog = Catalog::scan(folder).map_err(report)?;
        let folder = catalog.root().to_owned();
        let index = self
            .settings
            .folders
            .iter()
            .position(|path| path == &folder);
        self.settings.current = index.unwrap_or(self.settings.folders.len());
        if index.is_none() {
            self.settings.folders.push(folder);
        }
        self.filter.clear();
        self.notice = None;
        self.reset_project_view();
        self.set_catalog(catalog, None, false);
        Ok(())
    }

    fn load_project(&mut self, restore: Option<&Path>) {
        self.notice = None;
        self.settings.current = self
            .settings
            .current
            .min(self.settings.folders.len().saturating_sub(1));
        let Some(folder) = self.settings.folders.get(self.settings.current) else {
            self.catalog = None;
            self.document = None;
            return;
        };
        let loaded = folder.canonicalize().and_then(|canonical| {
            if &canonical != folder {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "This path now points to another folder. Add the new folder to open it.",
                ));
            }
            Catalog::scan(folder)
        });
        match loaded {
            Ok(catalog) => self.set_catalog(catalog, restore, self.show_source),
            Err(error) => {
                self.notice = Some(format!("Could not open {}. {error}", project_path(folder)));
                self.catalog = None;
                self.document = None;
            }
        }
    }

    fn set_catalog(&mut self, catalog: Catalog, restore: Option<&Path>, show_source: bool) {
        let restored = restore.and_then(|path| catalog.find(path));
        self.document = restored
            .or_else(|| catalog.preferred_document())
            .map(|entry| open_document(&catalog, entry));
        self.show_source = restored.is_some() && show_source;
        self.markdown.clear_scrollable();
        self.workflows = Workflow::discover(&catalog);
        self.catalog = Some(Arc::new(catalog));
        self.activity = None;
        self.pending_activity = None;
    }

    fn reset_project_view(&mut self) {
        self.tab = ProjectTab::Workflow;
        self.workflow_view = WorkflowView::default();
        self.overview = Overview::default();
    }

    fn select_document(&mut self, path: &Path) {
        if let Some(catalog) = &self.catalog
            && let Some(entry) = catalog.find(path)
        {
            self.document = Some(open_document(catalog, entry));
            self.show_source = false;
            self.notice = None;
        }
    }

    fn pick_folder(&mut self) {
        let folder = rfd::FileDialog::new()
            .set_title("Choose an AI-DLC project folder")
            .pick_folder();
        if let Some(folder) = folder
            && let Err(error) = self.add_project(&folder)
        {
            self.notice = Some(error);
        }
    }

    fn refresh(&mut self) {
        let current = self.document.as_ref().map(|doc| doc.entry.path.clone());
        self.load_project(current.as_deref());
    }

    fn toolbar(&mut self, context: &egui::Context) {
        egui::TopBottomPanel::top("toolbar")
            .frame(
                Frame::new()
                    .fill(CHROME)
                    .inner_margin(Margin::symmetric(16, 8)),
            )
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("AI-DLC").size(17.0).strong().color(ACCENT));
                    ui.label(RichText::new("Project Reader").size(18.0).strong());
                    ui.add_space(12.0);

                    let previous = self.settings.current;
                    let current = self.settings.folders.get(previous);
                    let mut forget = false;
                    if let Some(current) = current {
                        let selected_name = project_name(current);
                        egui::ComboBox::from_id_salt("projects")
                            .width(172.0)
                            .selected_text(selected_name)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for (index, folder) in self.settings.folders.iter().enumerate() {
                                    ui.selectable_value(
                                        &mut self.settings.current,
                                        index,
                                        project_name(folder),
                                    )
                                    .with_pointer()
                                    .on_hover_text(project_path(folder));
                                }
                                ui.separator();
                                forget = ui.button("Forget project").with_pointer().clicked();
                            })
                            .response
                            .with_pointer();
                    }
                    if forget {
                        self.settings.folders.remove(previous);
                        self.filter.clear();
                        self.reset_project_view();
                        self.load_project(None);
                    } else if self.settings.current != previous {
                        self.filter.clear();
                        self.reset_project_view();
                        self.load_project(None);
                    }
                    if !self.settings.folders.is_empty() {
                        if ui.button("Add project").with_pointer().clicked() {
                            self.pick_folder();
                        }
                        if ui.button("Refresh").with_pointer().clicked() {
                            self.refresh();
                        }
                    }
                });
            });

        if self.notice.is_some() {
            egui::TopBottomPanel::top("notice")
                .frame(
                    Frame::new()
                        .fill(PANEL)
                        .inner_margin(Margin::symmetric(18, 8)),
                )
                .show(context, |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("Dismiss").with_pointer().clicked() {
                            self.notice = None;
                        }
                        if let Some(notice) = &self.notice {
                            ui.label(notice);
                        }
                    });
                });
        }

        if self.catalog.is_some() {
            egui::TopBottomPanel::top("project_tabs")
                .frame(
                    Frame::new()
                        .fill(CHROME)
                        .inner_margin(Margin::symmetric(18, 7)),
                )
                .show(context, |ui| {
                    ui.horizontal(|ui| {
                        for (tab, label) in [
                            (ProjectTab::Workflow, "Workflow"),
                            (ProjectTab::Activity, "Activity"),
                            (ProjectTab::Artifacts, "Artifacts"),
                            (ProjectTab::Guide, "AI-DLC Guide"),
                        ] {
                            ui.selectable_value(&mut self.tab, tab, label)
                                .with_pointer();
                        }
                    });
                });
        }
    }

    fn show_overview(&mut self, context: &egui::Context) {
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        if self.activity.is_none() && self.pending_activity.is_none() {
            let catalog = Arc::clone(catalog);
            let repaint = context.clone();
            let (send, receive) = mpsc::channel();
            let worker = std::thread::Builder::new()
                .name("project-activity".to_owned())
                .spawn(move || {
                    let activity = Activity::load(&catalog);
                    let _ = send.send(activity);
                    repaint.request_repaint();
                });
            if let Err(error) = worker {
                self.activity = Some(Activity {
                    git_note: Some(format!("Activity could not load. {error}")),
                    ..Activity::default()
                });
            } else {
                self.pending_activity = Some(receive);
            }
        }
        if let Some(pending) = &self.pending_activity {
            match pending.try_recv() {
                Ok(activity) => {
                    self.activity = Some(activity);
                    self.pending_activity = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.activity = Some(Activity {
                        git_note: Some(
                            "Activity could not load. Try refreshing this project.".to_owned(),
                        ),
                        ..Activity::default()
                    });
                    self.pending_activity = None;
                }
                Err(TryRecvError::Empty) => (),
            }
        }
        let selected = self.overview.show(
            context,
            catalog,
            self.activity.as_ref(),
            &project_name(catalog.root()),
        );
        if let Some(selected) = selected {
            self.select_document(&selected);
            self.tab = ProjectTab::Artifacts;
            context.request_repaint();
        }
    }

    fn sidebar(&mut self, context: &egui::Context) {
        let Some(catalog) = &self.catalog else {
            return;
        };
        let active = self.document.as_ref().map(|doc| doc.entry.path.as_path());
        let width = context.content_rect().width();
        let mut chosen = None;
        egui::SidePanel::left("artifacts")
            .default_width(420.0)
            .width_range(270.0..=(width * 0.55).max(270.0))
            .resizable(true)
            .frame(Frame::new().fill(CHROME).inner_margin(14.0))
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Artifacts").size(18.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{} files", catalog.documents().count()));
                    });
                });
                ui.add_space(8.0);
                let filter_id = Id::new("artifact_filter");
                if ui.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) {
                    ui.memory_mut(|memory| memory.request_focus(filter_id));
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .id(filter_id)
                        .hint_text("Filter artifacts…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(10.0);
                ui.separator();
                ui.push_id(catalog.root(), |ui| {
                    chosen = browse(ui, catalog, &self.workflows, &self.filter, active)
                        .map(|doc| doc.path.clone());
                });
            });
        if let Some(path) = chosen {
            self.select_document(&path);
        }
    }

    fn reading_pane(&mut self, context: &egui::Context) {
        egui::CentralPanel::default()
            .frame(Frame::new().fill(CANVAS))
            .show(context, |ui| {
                let Some(document) = &self.document else {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() * 0.26).max(24.0));
                        if self.settings.folders.is_empty() {
                            ui.label(RichText::new("Open an AI-DLC project").size(30.0).strong());
                            ui.add_space(6.0);
                            ui.weak("Choose a folder that contains aidlc, dlc, or aidlc-docs.");
                            ui.add_space(14.0);
                            if ui.button("Add project").with_pointer().clicked() {
                                self.pick_folder();
                            }
                        } else if self.catalog.is_some() {
                            ui.heading("No artifacts to read yet");
                            ui.weak("Refresh after AI-DLC produces output in this project.");
                        } else {
                            ui.heading("Project unavailable");
                            ui.weak("Choose another project or refresh the current folder.");
                        }
                    });
                    return;
                };

                Frame::new()
                    .inner_margin(Margin::symmetric(24, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(document_title(&document.entry)).strong());
                            ui.label(
                                RichText::new(document.entry.format.label())
                                    .small()
                                    .color(ACCENT),
                            );
                        });
                        ui.label(
                            RichText::new(artifact_path(&document.entry.path))
                                .small()
                                .weak(),
                        );
                        if let Ok(contents) = &document.contents {
                            ui.horizontal(|ui| {
                                if document.entry.format != Format::Text {
                                    ui.selectable_value(&mut self.show_source, false, "Read")
                                        .with_pointer();
                                    ui.selectable_value(&mut self.show_source, true, "Source")
                                        .with_pointer();
                                }
                                if ui.button("Copy source").with_pointer().clicked() {
                                    ui.ctx().copy_text(contents.source.clone());
                                }
                            });
                        }
                    });
                ui.separator();

                let id = (
                    self.settings.current,
                    &document.entry.path,
                    self.show_source,
                );
                egui::ScrollArea::both()
                    .id_salt(id)
                    .auto_shrink([false; 2])
                    .show(ui, |ui| {
                        let margin = ((ui.available_width() - 820.0) / 2.0).max(24.0);
                        ui.horizontal_top(|ui| {
                            ui.add_space(margin);
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 24.0).clamp(180.0, 820.0));
                                ui.add_space(21.0);
                                render_document(ui, document, self.show_source, &mut self.markdown);
                                ui.add_space(30.0);
                            });
                        });
                    });
            });

        // Keep document link clicks inside the catalog before eframe handles platform commands.
        let mut destination = None;
        context.output_mut(|output| {
            output.commands.retain(|command| {
                if let egui::OutputCommand::OpenUrl(url) = command {
                    destination = Some(url.url.clone());
                    false
                } else {
                    true
                }
            });
        });
        if let Some(destination) = destination
            && let Some(catalog) = &self.catalog
            && let Some(document) = &self.document
        {
            if let Some(linked) = catalog.resolve_link(&document.entry, &destination) {
                let path = linked.path.clone();
                self.select_document(&path);
                context.request_repaint();
            } else {
                self.notice = Some(
                    "This link does not point to a readable artifact in this project.".to_owned(),
                );
            }
        }
    }

    fn show(&mut self, context: &egui::Context) {
        self.toolbar(context);
        match (&self.catalog, &self.tab) {
            (Some(catalog), ProjectTab::Workflow) => {
                let path = self.workflow_view.show(
                    context,
                    catalog,
                    &self.workflows,
                    &project_name(catalog.root()),
                );
                if let Some(path) = path {
                    self.select_document(&path);
                    self.tab = ProjectTab::Artifacts;
                    context.request_repaint();
                }
            }
            (Some(_), ProjectTab::Activity) => self.show_overview(context),
            (Some(_), ProjectTab::Guide) => show_guide(context),
            _ => {
                self.sidebar(context);
                self.reading_pane(context);
            }
        }
    }
}

impl eframe::App for ReaderApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.show(context);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.settings);
    }
}

fn open_document(catalog: &Catalog, entry: &Document) -> OpenDocument {
    let contents = catalog.read(entry).map(|source| {
        let formatted_json = if entry.format == Format::Json {
            serde_json::from_str::<serde_json::Value>(&source)
                .ok()
                .and_then(|json| serde_json::to_string_pretty(&json).ok())
        } else {
            None
        };
        DocumentText {
            source,
            formatted_json,
        }
    });
    OpenDocument {
        entry: entry.clone(),
        contents: contents.map_err(|error| error.to_string()),
    }
}

fn render_document(
    ui: &mut Ui,
    document: &OpenDocument,
    show_source: bool,
    cache: &mut CommonMarkCache,
) {
    let text = match &document.contents {
        Ok(text) => text,
        Err(error) => {
            ui.heading("Could not read artifact");
            ui.label(error);
            return;
        }
    };
    if document.entry.format == Format::Markdown && !show_source {
        CommonMarkViewer::new()
            .render_html_fn(Some(&render_markdown_html))
            .show(ui, cache, &text.source);
    } else {
        let mut contents = if document.entry.format == Format::Json && !show_source {
            text.formatted_json.as_deref().unwrap_or(&text.source)
        } else {
            &text.source
        };
        ui.add(
            egui::TextEdit::multiline(&mut contents)
                .font(TextStyle::Monospace)
                .frame(false)
                .desired_width(f32::INFINITY),
        );
    }
}

fn render_markdown_html(ui: &mut Ui, html: &str) {
    let html = html.trim();
    if !html.is_empty() && !html.starts_with("<!--") {
        ui.label(html);
    }
}

fn project_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || project_path(path),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn style(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let inter = "Inter".to_owned();
    fonts.font_data.insert(
        inter.clone(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, inter);
    let thai = "Noto Sans Thai".to_owned();
    fonts.font_data.insert(
        thai.clone(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/NotoSansThai.ttf")).into(),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push(thai.clone());
    }
    context.set_fonts(fonts);

    crate::theme::apply(context);
    context.style_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(14.0));
        style
            .text_styles
            .insert(TextStyle::Heading, FontId::proportional(26.0));
        style.spacing.item_spacing = egui::vec2(7.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 3.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_tables_render_at_minimum_and_default_widths() {
        let project = tempfile::tempdir().unwrap();
        let records = project.path().join("aidlc-docs");
        std::fs::create_dir(&records).unwrap();
        std::fs::write(records.join("aidlc-state.md"), "## Stage Progress\n### CONSTRUCTION PHASE\n- [?] code-generation — EXECUTE\n## Current Status\n- **Lifecycle Phase**: CONSTRUCTION\n- **Current Stage**: code-generation\n- **Status**: Awaiting Approval\n").unwrap();
        std::fs::write(records.join("audit.md"), "## Approval\n**Timestamp**: 2024-06-01T13:00:00Z\n**Event**: GATE_APPROVED\n**Git Name**: Reviewer\n").unwrap();
        let mut app = ReaderApp::default();
        app.add_project(project.path()).unwrap();
        app.activity = Some(Activity::load(app.catalog.as_ref().unwrap()));

        for width in [680.0, 1120.0] {
            let context = egui::Context::default();
            style(&context);
            for (tab, expected) in [
                (ProjectTab::Workflow, "APPROVAL"),
                (ProjectTab::Activity, "TIME (UTC)"),
                (ProjectTab::Artifacts, "PATH"),
                (ProjectTab::Guide, "DOCUMENTATION"),
            ] {
                app.tab = tab;
                let mut text = String::new();
                for _ in 0..2 {
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width, 780.0),
                        )),
                        ..Default::default()
                    };
                    let output = context.run(input, |ctx| app.show(ctx));
                    text.clear();
                    for shape in output.shapes {
                        collect_text(&shape.shape, &mut text);
                    }
                }
                assert!(
                    text.contains(expected),
                    "Missing {expected} at {width}: {text}"
                );
            }
        }
    }

    #[test]
    fn bundled_fonts_cover_thai_in_reading_and_source_views() {
        let context = egui::Context::default();
        style(&context);
        let _ = context.run(egui::RawInput::default(), |context| {
            context.fonts_mut(|fonts| {
                assert!(fonts.has_glyphs(&FontId::proportional(14.0), "โครงการ"));
                assert!(fonts.has_glyphs(&FontId::monospace(15.0), "ข้อกำหนด"));
            });
        });
    }

    #[test]
    fn markdown_preview_hides_comments_and_source_preserves_them() {
        let document = OpenDocument {
            entry: Document {
                path: "memory/project.md".into(),
                format: Format::Markdown,
            },
            contents: Ok(DocumentText {
                source: "# Visible heading\n\n<!-- hidden comment -->\n\nVisible paragraph".into(),
                formatted_json: None,
            }),
        };
        let preview = rendered_text(&document, false);
        assert!(preview.contains("Visible heading"));
        assert!(preview.contains("Visible paragraph"));
        assert!(!preview.contains("hidden comment"));
        assert!(rendered_text(&document, true).contains("hidden comment"));
    }

    fn rendered_text(document: &OpenDocument, source: bool) -> String {
        let context = egui::Context::default();
        let output = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                render_document(ui, document, source, &mut CommonMarkCache::default());
            });
        });
        let mut text = String::new();
        for clipped in output.shapes {
            collect_text(&clipped.shape, &mut text);
        }
        text
    }

    fn collect_text(shape: &egui::Shape, text: &mut String) {
        match shape {
            egui::Shape::Text(shape) => text.push_str(&shape.galley.job.text),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect_text(shape, text)),
            _ => (),
        }
    }
}
