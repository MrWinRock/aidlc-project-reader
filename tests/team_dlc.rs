use std::{fs, path::Path};

use aidlc_project_reader::{
    activity::Activity,
    catalog::Catalog,
    workflow::{Phase, StageState, Workflow},
};

#[test]
fn reads_team_dlc_alongside_a_memory_space() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path();
    for (path, contents) in [
        ("aidlc/spaces/default/memory/project.md", "Project"),
        ("dlc/.local/active-intent", "example"),
        (
            "dlc/intents/example/state.json",
            r#"{"label":"Example","status":"running","plan":["code-generation","build-and-test"],"units":{"order":["api"]},"stages":{"build-and-test":{"status":"pending"}}}"#,
        ),
        (
            "dlc/intents/example/construction/api/unit.json",
            r#"{"owner":"Ada","stages":{"code-generation":{"status":"awaiting-approval"}},"checkpoint":{"status":"pending"}}"#,
        ),
        (
            "dlc/intents/example/construction/api/verification.log",
            "passed",
        ),
        (
            "dlc/intents/example/audit/ada.md",
            "| time (UTC) | event | stage | unit | by | note |\n| 2026-12-02T09:28:39Z | GATE_OPENED | code-generation | api | Ada | review |",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }
    let catalog = Catalog::scan(root).unwrap();
    assert_eq!(catalog.spaces.len(), 2);
    assert!(
        catalog
            .preferred_document()
            .unwrap()
            .path
            .ends_with("example/state.json")
    );
    assert!(
        catalog
            .find(Path::new(
                "dlc/intents/example/construction/api/verification.log"
            ))
            .is_some()
    );
    let workflows = Workflow::discover(&catalog);
    let workflow = &workflows[0];
    assert!(workflow.active);
    assert_eq!(workflow.name, "Example");
    let state = workflow.state.as_ref().unwrap();
    assert_eq!(state.current_phase, Some(Phase::Construction));
    assert_eq!(state.next_stage.as_deref(), Some("build-and-test"));
    assert_eq!(state.stages[0].state, StageState::AwaitingApproval);
    assert_eq!(state.pending_units().count(), 1);
    let activity = Activity::load(&catalog);
    assert_eq!(activity.entries.len(), 1);
    assert_eq!(activity.entries[0].actor.as_deref(), Some("Ada"));
    assert_eq!(
        activity.entries[0].stage.as_deref(),
        Some("code-generation")
    );
}
