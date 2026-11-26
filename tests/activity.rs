use std::{fs, path::Path, process::Command};

use aidlc_project_reader::{
    activity::{Activity, Source},
    catalog::Catalog,
};
use tempfile::TempDir;

fn artifact(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .current_dir(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "Commit Author")
        .env("GIT_AUTHOR_EMAIL", "author@example.test")
        .env("GIT_COMMITTER_NAME", "Commit Committer")
        .env("GIT_COMMITTER_EMAIL", "committer@example.test")
        .env("GIT_AUTHOR_DATE", "2026-11-26T11:00:00+07:00")
        .env("GIT_COMMITTER_DATE", "2026-11-26T12:00:00+07:00")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn merges_git_and_audit_history_with_recorded_attribution() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    git(root, &["init", "--quiet"]);
    git(
        root,
        &[
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--allow-empty",
            "-m",
            "Implement checkout",
        ],
    );
    let shard = "aidlc/spaces/default/intents/261126-checkout/audit/workstation-a12.md";
    artifact(
        root,
        shard,
        "## Gate Approved\n**Timestamp**: 2026-11-26T04:30:00Z\n**Event**: GATE_APPROVED\n**Stage**: requirements-analysis\n**Git Name**: Reviewer\n\n---\n\n## Stage Start\n**Timestamp**: 2026-11-26T03:35:00Z\n**Event**: STAGE_STARTED\n**Stage**: requirements-analysis\n**Agent**: aidlc-product-agent\n\n---\n\n## Artifact Created\n**Timestamp**: 2026-11-26T04:10:00Z\n**Event**: ARTIFACT_CREATED\n**Tool**: Write\n**File**: <project-dir>/aidlc/spaces/default/intents/261126-checkout/requirements.md\n",
    );
    artifact(
        root,
        "aidlc/spaces/default/intents/261126-checkout/requirements.md",
        "# Requirements",
    );
    let catalog = Catalog::scan(root).unwrap();
    let activity = Activity::load(&catalog);
    let rows = &activity.entries;
    assert_eq!(
        rows.iter().map(|row| row.source).collect::<Vec<_>>(),
        [Source::Git, Source::Aidlc, Source::Aidlc, Source::Aidlc]
    );
    assert_eq!(rows[0].actor.as_deref(), Some("Commit Author"));
    assert_eq!(rows[0].committer.as_deref(), Some("Commit Committer"));
    assert_eq!(rows[0].title, "Implement checkout");
    assert_eq!(rows[1].actor.as_deref(), Some("Reviewer"));
    assert_eq!(rows[1].audit_path.as_deref(), Some(Path::new(shard)));
    assert!(rows[2].actor.is_none());
    assert!(rows[2].artifact_path.is_some());
    assert_eq!(rows[3].actor.as_deref(), Some("aidlc-product-agent"));
}

#[test]
fn reads_legacy_events_without_using_the_parent_checkout() {
    let parent = TempDir::new().unwrap();
    git(parent.path(), &["init", "--quiet"]);
    git(
        parent.path(),
        &[
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--allow-empty",
            "-m",
            "Outside project",
        ],
    );
    let project = parent.path().join("project");
    artifact(
        &project,
        "aidlc-docs/audit.md",
        "# Audit Log\n\n## Approval\n**Timestamp**: 2024-06-01T13:00:00Z\n**Event**: GATE_APPROVED\n**Git Name**: Legacy reviewer\n\n---\n\n## Requirements analysis\n**Timestamp**: 2024-06-01T12:00:00Z\n**User Input**: Continue\n**AI Response**: Requirements recorded\n**Context**: Inception\n\n---\n\n## Broken\n**Event**: STAGE_COMPLETED\n",
    );
    let activity = Activity::load(&Catalog::scan(&project).unwrap());
    assert_eq!(activity.entries.len(), 2);
    assert_eq!(
        activity.entries[0].actor.as_deref(),
        Some("Legacy reviewer")
    );
    assert_eq!(activity.entries[1].title, "Requirements analysis");
    assert!(activity.entries[1].actor.is_none());
}

#[test]
fn leaves_usage_breakdowns_out_of_the_contributor_list() {
    let project = TempDir::new().unwrap();
    artifact(
        project.path(),
        "aidlc/spaces/default/intents/demo/audit/workstation.md",
        "## Stage Completed\n**Timestamp**: 2026-11-26T04:30:00Z\n**Event**: STAGE_COMPLETED\n**Stage**: requirements-analysis\n**By Agent**: main=1.98; aidlc-product-agent=2.04\n",
    );
    let activity = Activity::load(&Catalog::scan(project.path()).unwrap());
    assert_eq!(activity.entries.len(), 1);
    assert!(activity.entries[0].actor.is_none());
}

#[test]
#[ignore = "requires project paths in AIDLC_READER_VERIFY_PROJECTS"]
fn loads_activity_in_real_projects() {
    let input = std::env::var_os("AIDLC_READER_VERIFY_PROJECTS").unwrap();
    for project in std::env::split_paths(&input) {
        let activity = Activity::load(&Catalog::scan(&project).unwrap());
        let commits = activity
            .entries
            .iter()
            .filter(|entry| entry.source == Source::Git)
            .count();
        let audit_events = activity.entries.len() - commits;
        assert!(
            commits > 0,
            "{}: {:?}",
            project.display(),
            activity.git_note
        );
        assert_eq!(0, activity.skipped_audits);
        if audit_events > 0 {
            assert!(
                activity
                    .entries
                    .iter()
                    .any(|entry| entry.artifact_path.is_some()),
                "{}: no audit links resolved",
                project.display()
            );
        }
        assert!(
            activity
                .entries
                .windows(2)
                .all(|entries| entries[0].date >= entries[1].date)
        );
        println!(
            "{}: {commits} commits, {audit_events} audit events",
            project.display()
        );
    }
}
