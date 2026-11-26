use std::{fs, io, path::Path};

use aidlc_project_reader::catalog::{Catalog, Format};
use tempfile::TempDir;

fn artifact(root: &Path, path: &str, contents: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

#[test]
fn discovers_current_intents_and_reads_documents_unchanged() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    let path = "aidlc/spaces/payments/intents/261126-checkout/inception/requirements-analysis/requirements.md";
    let contents = "# Requirements\n\n| ID | Detail |\n| --- | --- |\n| R1 | Checkout |\n";
    artifact(root, path, contents);
    artifact(root, "aidlc/active-space", "payments\n");
    artifact(
        root,
        "aidlc/spaces/payments/intents/active-intent",
        "261126-checkout\n",
    );
    artifact(
        root,
        "aidlc/spaces/payments/intents/intents.json",
        r#"[{"dirName":"261126-checkout","slug":"checkout","status":"in-flight"}]"#,
    );

    let catalog = Catalog::scan(root).unwrap();
    let space = &catalog.spaces[0];
    assert_eq!(space.name, "payments");
    assert!(space.active);
    let intent = &space.intents[0];
    assert_eq!(intent.id, "261126-checkout");
    assert_eq!(intent.name, "checkout");
    assert_eq!(intent.status.as_deref(), Some("in-flight"));
    assert!(intent.active);
    let doc = &intent.documents[0];
    assert_eq!(doc.path, Path::new(path));
    assert_eq!(doc.format, Format::Markdown);
    assert_eq!(catalog.read(doc).unwrap(), contents);
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), contents);
}

#[test]
fn includes_memory_and_legacy_outputs_without_leaking_runtime_or_source_files() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    for path in [
        "aidlc/spaces/default/memory/project.md",
        "aidlc-docs/construction/build-and-test/test-results.md",
        "aidlc/.aidlc-sessions/transcript.md",
        "aidlc/spaces/default/knowledge/documents/user-original.md",
        "aidlc/active-memory/project.md",
        "aidlc-docs/.aidlc-engine/runtime.md",
        "src/README.md",
    ] {
        artifact(root, path, "# Document\n");
    }

    let catalog = Catalog::scan(root).unwrap();
    let space = &catalog.spaces[0];
    assert!(space.intents.is_empty());
    assert_eq!(space.memory.len(), 1);
    assert_eq!(
        space.memory[0].path,
        Path::new("aidlc/spaces/default/memory/project.md")
    );
    assert_eq!(catalog.legacy.len(), 1);
    assert_eq!(
        catalog.legacy[0].path,
        Path::new("aidlc-docs/construction/build-and-test/test-results.md")
    );
}

#[test]
fn discovers_files_when_intent_metadata_is_incomplete() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    artifact(
        root,
        "aidlc/spaces/default/intents/intents.json",
        "{partial",
    );
    artifact(
        root,
        "aidlc/spaces/default/intents/261126-demo/runtime-graph.json",
        "{}",
    );
    artifact(
        root,
        "aidlc/spaces/default/intents/261126-demo/.aidlc-engine/private.json",
        "{}",
    );
    artifact(
        root,
        "aidlc/spaces/default/intents/261126-demo/verification/traceability.json",
        "\u{feff}{\"ok\":true}",
    );
    artifact(
        root,
        "aidlc/spaces/default/intents/261126-demo/verification-command.txt",
        "echo demo",
    );

    let catalog = Catalog::scan(root).unwrap();
    let intent = &catalog.spaces[0].intents[0];
    assert_eq!(intent.id, "261126-demo");
    assert_eq!(intent.documents.len(), 2);
    let json = intent
        .documents
        .iter()
        .find(|doc| doc.format == Format::Json)
        .unwrap();
    assert_eq!(catalog.read(json).unwrap(), r#"{"ok":true}"#);
}

#[test]
fn rejects_a_project_without_an_aidlc_output_directory() {
    let project = TempDir::new().unwrap();
    artifact(project.path(), "README.md", "# Project");
    assert_eq!(
        Catalog::scan(project.path()).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
}

#[test]
fn refuses_to_read_a_forged_path_outside_the_catalog() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    artifact(root, "aidlc-docs/requirements.md", "# Requirements");
    artifact(root, "private.txt", "unrelated file");
    let catalog = Catalog::scan(root).unwrap();
    let mut forged = catalog.legacy[0].clone();
    forged.path = "aidlc-docs/../private.txt".into();
    assert_eq!(
        catalog.read(&forged).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}

#[test]
fn rejects_artifacts_beyond_the_reader_size_limit() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    artifact(root, "aidlc-docs/large.md", "");
    fs::OpenOptions::new()
        .write(true)
        .open(root.join("aidlc-docs/large.md"))
        .unwrap()
        .set_len(8 * 1024 * 1024)
        .unwrap();
    let catalog = Catalog::scan(root).unwrap();
    assert_eq!(
        catalog.read(&catalog.legacy[0]).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
}

#[test]
fn resolves_relative_markdown_links_to_indexed_artifacts_only() {
    let project = TempDir::new().unwrap();
    let root = project.path();
    artifact(
        root,
        "aidlc-docs/inception/requirements.md",
        "# Requirements",
    );
    artifact(root, "aidlc-docs/construction/plan.md", "# Plan");
    artifact(root, "README.md", "# Project");
    let catalog = Catalog::scan(root).unwrap();
    let doc = catalog
        .find(Path::new("aidlc-docs/inception/requirements.md"))
        .unwrap();
    let linked = catalog
        .resolve_link(doc, "../construction/plan.md#steps")
        .unwrap();
    assert_eq!(linked.path, Path::new("aidlc-docs/construction/plan.md"));
    assert!(catalog.resolve_link(doc, "../../README.md").is_none());
    assert!(catalog.resolve_link(doc, "https://example.com").is_none());
}

#[test]
fn skips_a_linked_optional_directory_without_hiding_the_project() {
    let project = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    artifact(
        project.path(),
        "aidlc/spaces/default/intents/demo/requirements.md",
        "# Requirements",
    );
    artifact(outside.path(), "private.md", "private");
    link_directory(
        outside.path(),
        &project.path().join("aidlc/spaces/default/memory"),
    );
    let catalog = Catalog::scan(project.path()).unwrap();
    assert_eq!(catalog.documents().count(), 1);
    assert!(catalog.spaces[0].memory.is_empty());
}

#[test]
fn refuses_to_read_through_a_project_root_replaced_with_a_link() {
    let parent = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let project = parent.path().join("project");
    let relative = "aidlc-docs/requirements.md";
    artifact(&project, relative, "# Requirements");
    artifact(outside.path(), relative, "private");
    let catalog = Catalog::scan(&project).unwrap();
    fs::rename(&project, parent.path().join("old-project")).unwrap();
    link_directory(outside.path(), &project);
    let result = catalog.read(&catalog.legacy[0]);
    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
}

fn link_directory(destination: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(destination, link).unwrap();
    #[cfg(windows)]
    {
        let output = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", "New-Item -ItemType Junction -Path $env:READER_TEST_LINK -Target $env:READER_TEST_DESTINATION -ErrorAction Stop | Out-Null"])
            .env("READER_TEST_LINK", link)
            .env("READER_TEST_DESTINATION", destination)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[ignore = "requires project paths in AIDLC_READER_VERIFY_PROJECTS"]
fn loads_local_project_artifacts() {
    let input =
        std::env::var_os("AIDLC_READER_VERIFY_PROJECTS").expect("Set AIDLC_READER_VERIFY_PROJECTS");
    let roots: Vec<_> = std::env::split_paths(&input).collect();
    assert!(!roots.is_empty());
    for root in roots {
        let catalog = Catalog::scan(&root).unwrap();
        let count = catalog.documents().count();
        assert!(count > 0, "{} has no readable artifacts", root.display());
        for doc in catalog.documents() {
            catalog
                .read(doc)
                .unwrap_or_else(|error| panic!("{}: {error}", doc.path.display()));
        }
        let intents = catalog
            .spaces
            .iter()
            .map(|space| space.intents.len())
            .sum::<usize>();
        println!("{}: {count} artifacts, {intents} intents", root.display());
    }
}

#[cfg(unix)]
#[test]
fn skips_links_and_detects_a_link_replaced_after_indexing() {
    use std::os::unix::fs::symlink;
    let project = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    artifact(
        project.path(),
        "aidlc-docs/requirements.md",
        "# Requirements",
    );
    artifact(outside.path(), "private.txt", "private");
    let source = outside.path().join("private.txt");
    symlink(&source, project.path().join("aidlc-docs/link.txt")).unwrap();
    let catalog = Catalog::scan(project.path()).unwrap();
    assert_eq!(catalog.legacy.len(), 1);
    let document = project.path().join("aidlc-docs/requirements.md");
    fs::remove_file(&document).unwrap();
    symlink(&source, &document).unwrap();
    assert_eq!(
        catalog.read(&catalog.legacy[0]).unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
}
