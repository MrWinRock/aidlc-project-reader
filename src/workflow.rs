use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::catalog::{Catalog, Document};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Initialization,
    Ideation,
    Inception,
    Construction,
    Operation,
}

impl Phase {
    pub const ALL: [Self; 5] = [
        Self::Initialization,
        Self::Ideation,
        Self::Inception,
        Self::Construction,
        Self::Operation,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Initialization => "Initialization",
            Self::Ideation => "Ideation",
            Self::Inception => "Inception",
            Self::Construction => "Construction",
            Self::Operation => "Operation",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let normalized = text.trim().to_ascii_lowercase();
        let name = normalized.strip_suffix(" phase").unwrap_or(&normalized);
        Self::ALL
            .into_iter()
            .find(|phase| name.eq_ignore_ascii_case(phase.label()))
            .or((name == "operations").then_some(Self::Operation))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageState {
    NotStarted,
    InProgress,
    AwaitingApproval,
    Revising,
    Completed,
    Skipped,
    OutsidePlan,
}

impl StageState {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotStarted => "Not started",
            Self::InProgress => "In progress",
            Self::AwaitingApproval => "Awaiting approval",
            Self::Revising => "Revising",
            Self::Completed => "Completed",
            Self::Skipped => "Skipped",
            Self::OutsidePlan => "Outside plan",
        }
    }

    fn read(value: &str) -> Option<Self> {
        match value.trim() {
            "[ ]" => Some(Self::NotStarted),
            "[-]" => Some(Self::InProgress),
            "[?]" => Some(Self::AwaitingApproval),
            "[R]" | "[r]" => Some(Self::Revising),
            "[x]" | "[X]" => Some(Self::Completed),
            "[S]" | "[s]" => Some(Self::Skipped),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Stage {
    pub id: String,
    pub phase: Phase,
    pub state: StageState,
}

#[derive(Debug)]
pub struct Unit {
    pub id: String,
    pub owner: Option<String>,
    pub checks: Vec<(String, StageState)>,
}

impl Unit {
    pub fn gate(&self) -> Option<StageState> {
        self.checks
            .iter()
            .find(|(name, _)| name == "gate")
            .map(|(_, state)| *state)
    }

    pub fn awaiting(&self) -> bool {
        self.checks
            .iter()
            .any(|(_, state)| *state == StageState::AwaitingApproval)
    }
}

#[derive(Debug, Default)]
pub struct WorkflowState {
    pub current_phase: Option<Phase>,
    pub current_stage: Option<String>,
    pub next_stage: Option<String>,
    pub status: Option<String>,
    pub phases: BTreeMap<Phase, String>,
    pub stages: Vec<Stage>,
    pub units: Vec<Unit>,
    pub settings: BTreeMap<String, String>,
}

const SETTINGS: [&str; 14] = [
    "Scope",
    "Project Type",
    "Depth",
    "Test Strategy",
    "Guard Policy",
    "Sensors",
    "Learnings",
    "Summary Confirmation",
    "Plan Approval",
    "Collaborators",
    "Construction Iteration",
    "Construction Execution",
    "Unit Gate Rhythm",
    "Workflow Profile",
];

impl WorkflowState {
    pub fn parse(markdown: &str) -> Self {
        let mut result = Self::default();
        let mut section = "";
        let mut phase = None;
        let mut unit_headers = Vec::new();
        for line in markdown.lines().map(str::trim_end) {
            if let Some(heading) = line.strip_prefix("## ") {
                section = heading.trim();
                phase = None;
                continue;
            }
            match section {
                "Stage Progress" => {
                    if let Some(heading) = line.strip_prefix("### ") {
                        phase = Phase::parse(heading);
                    } else if let Some(phase) = phase
                        && let Some(stage) = parse_stage(line, phase)
                    {
                        result.stages.push(stage);
                    }
                }
                "Unit Progress" if line.starts_with('|') && line.ends_with('|') => {
                    let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
                    if cells
                        .first()
                        .is_some_and(|cell| cell.eq_ignore_ascii_case("unit"))
                    {
                        unit_headers = cells;
                    } else if !unit_headers.is_empty()
                        && let Some(unit) = parse_unit(&unit_headers, &cells)
                    {
                        result.units.push(unit);
                    }
                }
                "Phase Progress" => {
                    if let Some((key, value)) = field(line)
                        && let Some(phase) = Phase::parse(key)
                    {
                        result.phases.insert(phase, value.to_owned());
                    }
                }
                "Current Status" => {
                    if let Some((key, value)) = field(line) {
                        match key {
                            "Lifecycle Phase" => result.current_phase = Phase::parse(value),
                            "Current Stage" => result.current_stage = recorded_value(value),
                            "Next Stage" => result.next_stage = recorded_value(value),
                            "Status" => result.status = recorded_value(value),
                            _ => (),
                        }
                    }
                }
                "Project Information" | "Scope Configuration" | "Runtime State" => {
                    if let Some((key, value)) = field(line)
                        && SETTINGS.contains(&key)
                        && let Some(value) = recorded_value(value)
                    {
                        result.settings.insert(key.to_owned(), value);
                    }
                }
                _ => (),
            }
        }
        result
    }

    pub fn pending_stages(&self) -> impl Iterator<Item = &Stage> {
        self.stages
            .iter()
            .filter(|stage| stage.state == StageState::AwaitingApproval)
    }

    pub fn pending_units(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|unit| unit.awaiting())
    }

    pub fn is_complete(&self) -> bool {
        self.status
            .as_deref()
            .is_some_and(|status| status.eq_ignore_ascii_case("Completed"))
    }

    pub fn has_progress(&self) -> bool {
        self.status.is_some() || !self.stages.is_empty() || !self.units.is_empty()
    }

    pub fn has_named_pending_stage(&self) -> bool {
        self.current_stage.is_some()
            && self
                .status
                .as_deref()
                .is_some_and(|status| status.to_ascii_lowercase().contains("awaiting approval"))
    }
}

fn field(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))
        .unwrap_or(line);
    let (key, value) = line.strip_prefix("**")?.split_once("**:")?;
    Some((key.trim(), value.trim()))
}

fn recorded_value(value: &str) -> Option<String> {
    let value = value.trim().trim_matches('`');
    (!matches!(
        value.to_ascii_lowercase().as_str(),
        "" | "-" | "—" | "none" | "n/a"
    ))
    .then(|| value.to_owned())
}

fn parse_stage(line: &str, phase: Phase) -> Option<Stage> {
    let line = line.trim_start();
    let line = line
        .strip_prefix("- ")
        .or_else(|| line.strip_prefix("* "))?;
    let mut state = StageState::read(line.get(..3)?)?;
    let rest = line.get(3..)?.trim();
    let (id, plan) = [" — ", " – ", " - "]
        .iter()
        .find_map(|separator| rest.split_once(separator))
        .unwrap_or((rest, ""));
    let id = recorded_value(id)?;
    if state == StageState::NotStarted && plan.trim().eq_ignore_ascii_case("skip") {
        state = StageState::OutsidePlan;
    }
    Some(Stage { id, phase, state })
}

fn parse_unit(headers: &[&str], cells: &[&str]) -> Option<Unit> {
    let id = recorded_value(cells.first()?)?;
    if id.starts_with('-') || id.starts_with(':') || cells.len() != headers.len() {
        return None;
    }
    let owner = headers
        .iter()
        .position(|key| key.eq_ignore_ascii_case("owner"))
        .and_then(|index| recorded_value(cells[index]));
    let checks = headers
        .iter()
        .skip(1)
        .zip(cells.iter().skip(1))
        .filter_map(|(key, cell)| Some((key.to_ascii_lowercase(), StageState::read(cell)?)))
        .collect();
    Some(Unit { id, owner, checks })
}

#[derive(Debug)]
pub struct Workflow {
    pub name: String,
    pub space: Option<String>,
    pub root: PathBuf,
    pub active: bool,
    pub registry_status: Option<String>,
    pub state_document: Option<PathBuf>,
    pub state: Option<WorkflowState>,
}

impl Workflow {
    pub fn discover(catalog: &Catalog) -> Vec<Self> {
        let mut workflows = Vec::new();
        for space in &catalog.spaces {
            for intent in &space.intents {
                let root = space.path.join("intents").join(&intent.id);
                let state_file = catalog.find(&root.join("aidlc-state.md"));
                workflows.push(Self {
                    name: intent.name.clone(),
                    space: Some(space.name.clone()),
                    root,
                    active: intent.active && (space.active || catalog.spaces.len() == 1),
                    registry_status: intent.status.clone(),
                    state_document: state_file.map(|doc| doc.path.clone()),
                    state: state_file
                        .and_then(|doc| catalog.read(doc).ok())
                        .map(|text| WorkflowState::parse(&text)),
                });
            }
        }
        if let Some(document) = catalog.find(Path::new("aidlc-docs/aidlc-state.md")) {
            workflows.push(Self {
                name: "Legacy workflow".to_owned(),
                space: None,
                root: PathBuf::from("aidlc-docs"),
                active: workflows.is_empty(),
                registry_status: None,
                state_document: Some(document.path.clone()),
                state: catalog
                    .read(document)
                    .ok()
                    .map(|text| WorkflowState::parse(&text)),
            });
        }
        workflows
    }

    pub fn documents<'a>(&'a self, catalog: &'a Catalog) -> impl Iterator<Item = &'a Document> {
        catalog
            .documents()
            .filter(|document| document.path.starts_with(&self.root))
    }

    pub fn stage_documents<'a>(
        &'a self,
        catalog: &'a Catalog,
        stage: &'a str,
    ) -> impl Iterator<Item = &'a Document> {
        self.documents(catalog).filter(move |document| {
            document.path.parent().is_some_and(|parent| {
                parent
                    .components()
                    .any(|component| component.as_os_str() == stage)
            })
        })
    }
}
