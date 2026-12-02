use std::{
    cmp::Reverse,
    collections::BTreeMap,
    env, io,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use chrono::{DateTime, Utc};

use crate::catalog::{Catalog, Document, Format};

const GIT_HISTORY_LIMIT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Aidlc,
    Git,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Aidlc => "AI-DLC",
            Self::Git => "Git",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Workflow,
    Decision,
    Artifact,
    Commit,
    Technical,
}

impl Action {
    pub const ALL: [Self; 5] = [
        Self::Decision,
        Self::Workflow,
        Self::Artifact,
        Self::Commit,
        Self::Technical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Workflow => "Workflow steps",
            Self::Decision => "People and decisions",
            Self::Artifact => "Artifacts",
            Self::Commit => "Git commits",
            Self::Technical => "Technical events",
        }
    }
}

#[derive(Debug)]
pub struct Entry {
    pub date: DateTime<Utc>,
    pub source: Source,
    pub action: Action,
    pub event: String,
    pub title: String,
    pub actor: Option<String>,
    pub committer: Option<String>,
    pub space: Option<String>,
    pub intent: Option<String>,
    pub stage: Option<String>,
    pub detail: Option<String>,
    pub audit_path: Option<PathBuf>,
    pub artifact_path: Option<PathBuf>,
    pub commit: Option<String>,
}

impl Entry {
    pub fn actors(&self) -> impl Iterator<Item = &str> {
        self.actor.as_deref().into_iter().chain(
            self.committer
                .as_deref()
                .filter(|committer| Some(*committer) != self.actor.as_deref()),
        )
    }
}

#[derive(Debug, Default)]
pub struct Activity {
    pub entries: Vec<Entry>,
    pub git_note: Option<String>,
    pub skipped_audits: usize,
}

impl Activity {
    pub fn load(catalog: &Catalog) -> Self {
        let mut result = Self::default();
        for space in &catalog.spaces {
            for document in &space.audit {
                result.add_audit(catalog, document, Some(&space.name), None);
            }
            for intent in &space.intents {
                let audit = space.path.join("intents").join(&intent.id).join("audit");
                for document in intent
                    .documents
                    .iter()
                    .filter(|document| document.path.starts_with(&audit))
                {
                    result.add_audit(catalog, document, Some(&space.name), Some(&intent.name));
                }
            }
        }
        for document in &catalog.legacy {
            if document.path.starts_with("aidlc-docs/audit")
                || document.path.ends_with("audit.md")
                || document.path.ends_with("audit-log.md")
            {
                result.add_audit(catalog, document, None, None);
            }
        }
        match read_git(catalog.root()) {
            Ok(mut entries) => {
                if entries.len() > GIT_HISTORY_LIMIT {
                    entries.truncate(GIT_HISTORY_LIMIT);
                    result.git_note = Some(format!(
                        "Showing the latest {GIT_HISTORY_LIMIT} Git commits."
                    ));
                }
                result.entries.extend(entries);
            }
            Err(message) => result.git_note = Some(message),
        }
        result.entries.sort_by_key(|entry| Reverse(entry.date));
        result
    }

    fn add_audit(
        &mut self,
        catalog: &Catalog,
        document: &Document,
        space: Option<&str>,
        intent: Option<&str>,
    ) {
        if document.format == Format::Markdown {
            match catalog.read(document) {
                Ok(markdown) => self
                    .entries
                    .extend(audit_entries(catalog, document, &markdown, space, intent)),
                Err(_) => self.skipped_audits += 1,
            }
        }
    }
}

fn audit_entries(
    catalog: &Catalog,
    document: &Document,
    markdown: &str,
    space: Option<&str>,
    intent: Option<&str>,
) -> Vec<Entry> {
    let mut result = Vec::new();
    let mut title = "";
    let mut fields = BTreeMap::new();
    let mut fence = None;
    let legacy = document.path.starts_with("aidlc-docs");
    let mut finish = |title: &str, fields: &BTreeMap<&str, &str>| {
        let field = |key| fields.get(key).copied().filter(|value| !value.is_empty());
        let Some(time) = field("Timestamp").and_then(timestamp) else {
            return;
        };
        let Some(event) = field("Event").or_else(|| {
            (legacy && fields.contains_key("User Input") && fields.contains_key("AI Response"))
                .then_some("LEGACY_ACTIVITY")
        }) else {
            return;
        };
        let action = event_action(event);
        let file = field("File")
            .or_else(|| field("Artifact Path"))
            .or_else(|| field("Output path"));
        let actor = ["Git Name", "Agent", "Agent Type", "Affirming User", "Actor"]
            .into_iter()
            .filter_map(field)
            .find(|value| {
                !value.eq_ignore_ascii_case("unknown") && !value.eq_ignore_ascii_case("user")
            });
        let artifact_path = file
            .and_then(|file| {
                let spelling = file.trim_matches('`').replace('\\', "/");
                let path =
                    PathBuf::from(spelling.strip_prefix("<project-dir>/").unwrap_or(&spelling));
                let relative = path.strip_prefix(catalog.root()).unwrap_or(&path);
                catalog.find(relative).or_else(|| {
                    document
                        .path
                        .parent()?
                        .parent()
                        .and_then(|record| catalog.find(&record.join(relative)))
                })
            })
            .map(|artifact| artifact.path.clone());
        result.push(Entry {
            date: time,
            source: Source::Aidlc,
            action,
            event: event.to_owned(),
            title: if title.is_empty() {
                event.replace('_', " ")
            } else {
                title.to_owned()
            },
            actor: actor.map(str::to_owned),
            committer: None,
            space: space.map(str::to_owned),
            intent: intent.map(str::to_owned),
            stage: field("Stage").or_else(|| field("Phase")).map(str::to_owned),
            detail: file
                .or_else(|| field("Unit"))
                .or_else(|| field("Note"))
                .or_else(|| {
                    (event == "LEGACY_ACTIVITY")
                        .then(|| field("Context"))
                        .flatten()
                })
                .map(str::to_owned),
            audit_path: Some(document.path.clone()),
            artifact_path,
            commit: None,
        });
    };

    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(if trimmed.starts_with('`') {
                "```"
            } else {
                "~~~"
            });
        } else if document.path.starts_with("dlc")
            && let Some(row) = trimmed.strip_prefix('|')
        {
            let cells: Vec<_> = row
                .trim_end()
                .trim_end_matches('|')
                .splitn(6, '|')
                .map(str::trim)
                .collect();
            if let [date, event, stage, unit, actor, note] = cells.as_slice() {
                let record = BTreeMap::from([
                    ("Timestamp", *date),
                    ("Event", *event),
                    ("Stage", *stage),
                    ("Unit", *unit),
                    ("Actor", *actor),
                    ("Note", *note),
                ]);
                finish("", &record);
            }
        } else if let Some(heading) = line.strip_prefix("## ") {
            finish(title, &fields);
            fields.clear();
            title = heading.trim();
        } else if line.trim_end() == "---" {
            finish(title, &fields);
            fields.clear();
            title = "";
        } else if let Some((key, value)) = line
            .strip_prefix("**")
            .and_then(|line| line.split_once("**:"))
        {
            fields.entry(key).or_insert(value.trim());
        }
    }
    finish(title, &fields);
    result
}

fn timestamp(date: &str) -> Option<DateTime<Utc>> {
    Some(DateTime::parse_from_rfc3339(date.trim()).ok()?.to_utc())
}

fn event_action(event: &str) -> Action {
    if event.starts_with("ARTIFACT_") || event.starts_with("DOCUMENT_") {
        Action::Artifact
    } else if event.starts_with("GATE_")
        || event.starts_with("CHECKPOINT_")
        || event.starts_with("DECISION_")
        || event.starts_with("PLAN_APPROVAL_")
        || event.ends_with("_RECORDED")
        || matches!(
            event,
            "QUESTION_ANSWERED" | "QUESTION_REPLIED" | "HUMAN_TURN" | "PRACTICES_AFFIRMED"
        )
    {
        Action::Decision
    } else if event == "LEGACY_ACTIVITY"
        || [
            "WORKFLOW_",
            "INTENT_",
            "PHASE_",
            "STAGE_",
            "UNIT_",
            "SUBAGENT_",
            "REVIEW_",
            "SWARM_",
        ]
        .iter()
        .any(|prefix| event.starts_with(prefix))
    {
        Action::Workflow
    } else {
        Action::Technical
    }
}

fn read_git(root: &Path) -> Result<Vec<Entry>, String> {
    if root.canonicalize().ok().as_deref() != Some(root) {
        return Err("The registered project folder is unavailable.".to_owned());
    }
    if !root.join(".git").exists() {
        return Err("This project folder has no Git worktree.".to_owned());
    }
    let git = env::var_os("PATH")
        .and_then(|paths| {
            env::split_paths(&paths)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(if cfg!(windows) { "git.exe" } else { "git" }))
                .find(|path| path.is_file())
        })
        .ok_or_else(|| {
            "Git was not found on PATH. Install Git to include commit history.".to_owned()
        })?;

    let run = |args: &[&str]| -> io::Result<Output> {
        let mut command = Command::new(&git);
        command
            .current_dir(root)
            .arg("--no-pager")
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_REPLACE_OBJECTS", "1");
        for key in [
            "GIT_DIR",
            "GIT_WORK_TREE",
            "GIT_COMMON_DIR",
            "GIT_NAMESPACE",
            "GIT_OBJECT_DIRECTORY",
            "GIT_ALTERNATE_OBJECT_DIRECTORIES",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_PARAMETERS",
        ] {
            command.env_remove(key);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        command.output()
    };

    let probe = run(&["rev-parse", "--is-inside-work-tree", "--show-prefix"])
        .map_err(|error| error.to_string())?;
    if !probe.status.success() || String::from_utf8_lossy(&probe.stdout).trim() != "true" {
        return Err("Git could not open the selected project as a worktree.".to_owned());
    }
    let limit = format!("--max-count={}", GIT_HISTORY_LIMIT + 1);
    let output = run(&[
        "log",
        "--exclude=refs/stash",
        "--exclude=refs/notes/*",
        "--all",
        &limit,
        "--no-patch",
        "--no-notes",
        "--no-show-signature",
        "--no-decorate",
        "--no-color",
        "-z",
        "--format=%H%x00%an%x00%cn%x00%cI%x00%s",
    ])
    .map_err(|error| format!("Git history could not be read. {error}"))?;
    if !output.status.success() {
        return Err("Git history could not be read from this worktree.".to_owned());
    }
    let output = String::from_utf8_lossy(&output.stdout);
    let fields: Vec<_> = output.split('\0').collect();
    Ok(fields
        .chunks_exact(5)
        .filter_map(|fields| {
            let [hash, author, committer, date, subject] = fields else {
                return None;
            };
            Some(Entry {
                date: timestamp(date)?,
                source: Source::Git,
                action: Action::Commit,
                event: "GIT_COMMIT".to_owned(),
                title: if subject.is_empty() {
                    "Commit".to_owned()
                } else {
                    (*subject).to_owned()
                },
                actor: (!author.is_empty()).then(|| (*author).to_owned()),
                committer: (!committer.is_empty()).then(|| (*committer).to_owned()),
                space: None,
                intent: None,
                stage: None,
                detail: None,
                audit_path: None,
                artifact_path: None,
                commit: Some((*hash).to_owned()),
            })
        })
        .collect())
}
