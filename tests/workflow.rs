use aidlc_project_reader::workflow::{Phase, StageState, WorkflowState};

#[test]
fn reads_progress_and_open_approvals_from_the_recorded_states() {
    let state = WorkflowState::parse(
        "# AI-DLC State Tracking\n\n## Project Information\n- **Scope**: classic\n\n## Phase Progress\n- **Inception**: Verified\n- **Construction**: Active\n\n## Stage Progress\n### INCEPTION PHASE\n- [x] requirements-analysis — EXECUTE\n- [ ] reverse-engineering — SKIP\n### CONSTRUCTION PHASE\n- [?] code-generation — EXECUTE\n- [R] nfr-design — EXECUTE\n- [S] ci-pipeline — EXECUTE\n\n## Unit Progress\n| unit | owner | code-generation | gate |\n| --- | --- | --- | --- |\n| u1-platform | Ada | [?] | [?] |\n| u2-reporting | - | [ ] | [ ] |\n\n## Current Status\n- **Lifecycle Phase**: CONSTRUCTION\n- **Current Stage**: code-generation\n- **Next Stage**: build-and-test\n- **Status**: Awaiting Approval\n",
    );

    assert_eq!(state.current_phase, Some(Phase::Construction));
    assert_eq!(state.current_stage.as_deref(), Some("code-generation"));
    assert_eq!(state.next_stage.as_deref(), Some("build-and-test"));
    assert_eq!(
        state.settings.get("Scope").map(String::as_str),
        Some("classic")
    );
    assert_eq!(
        state.phases.get(&Phase::Inception).map(String::as_str),
        Some("Verified")
    );
    assert_eq!(state.stages[1].state, StageState::OutsidePlan);
    assert_eq!(state.stages[3].state, StageState::Revising);
    assert_eq!(state.stages[4].state, StageState::Skipped);
    assert_eq!(state.pending_stages().count(), 1);
    assert_eq!(state.units[0].owner.as_deref(), Some("Ada"));
    assert_eq!(state.pending_units().count(), 1);
    assert!(state.units[1].owner.is_none());
}

#[test]
fn ignores_status_fields_outside_the_documented_state_sections() {
    let state = WorkflowState::parse(
        "## Notes\n- **Current Stage**: spoofed-stage\n- [?] spoofed-approval — EXECUTE\n\n## Current Status\n- **Lifecycle Phase**: OPERATION\n- **Current Stage**: observability-setup\n- **Next Stage**: none\n- **Status**: Completed\n",
    );
    assert_eq!(state.current_phase, Some(Phase::Operation));
    assert_eq!(state.current_stage.as_deref(), Some("observability-setup"));
    assert!(state.next_stage.is_none());
    assert_eq!(state.pending_stages().count(), 0);
    assert!(state.is_complete());
}

#[test]
#[ignore = "requires project paths in AIDLC_READER_VERIFY_PROJECTS"]
fn reads_workflow_progress_in_local_projects() {
    use aidlc_project_reader::{catalog::Catalog, workflow::Workflow};
    let input = std::env::var_os("AIDLC_READER_VERIFY_PROJECTS").unwrap();
    let mut active = 0;
    let mut complete = 0;
    let mut empty = 0;
    for project in std::env::split_paths(&input) {
        let catalog = Catalog::scan(&project).unwrap();
        let workflows = Workflow::discover(&catalog);
        println!("{}: {} workflows", project.display(), workflows.len());
        empty += usize::from(workflows.is_empty());
        for workflow in &workflows {
            let state = workflow
                .state
                .as_ref()
                .expect("expected a readable state file");
            assert!(state.current_stage.is_some());
            assert!(state.current_phase.is_some());
            assert!(!state.stages.is_empty());
            active += usize::from(!state.is_complete());
            complete += usize::from(state.is_complete());
            println!(
                "  {}: {:?}, {} units, {} pending stages",
                workflow.name,
                state.current_stage,
                state.units.len(),
                state.pending_stages().count()
            );
        }
    }
    assert!(active > 0 && complete > 0 && empty > 0);
}
