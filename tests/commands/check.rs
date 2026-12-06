use crate::utils::binary::{run, stderr, stdout};
use crate::utils::fixtures::{
    commit_changes, project, project_file, read, remotes, template_directory, template_revision,
    write_all,
};

#[test]
fn reviews_woodpecker_policy_without_repository_identity() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["woodpecker-settings.yaml"],"replace":[],"review":[]}"#;
    let initial = "repo:\n  name: jruz/template-rs\nsettings:\n  trusted: false\n";
    write_all(
        &template,
        &[
            ("template.json", manifest),
            ("woodpecker-settings.yaml", initial),
        ],
    );
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let config = project_file(&revision, "\"woodpecker-settings.yaml\"");
    let local = "repo:\n  name: jruz/project\nsettings:\n  trusted: false\n";
    write_all(
        root,
        &[
            ("template-sync.json", &config),
            ("woodpecker-settings.yaml", local),
        ],
    );
    for (arguments, expected) in [
        (&["check"][..], "in sync\n"),
        (&["check", "--review"][..], "no review differences\n"),
    ] {
        let output = run(root, origin, arguments);
        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(stdout(&output), expected);
    }
    let updated = "repo:\n  name: jruz/renamed-template\nsettings:\n  trusted: true\n";
    write_all(&template, &[("woodpecker-settings.yaml", updated)]);
    commit_changes(&template);
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "REVIEW woodpecker-settings.yaml\n");
    let reviewed = run(root, origin, &["check", "--review"]);
    assert!(reviewed.status.success(), "{}", stderr(&reviewed));
    let report = stdout(&reviewed);
    assert!(report.contains("REVIEW woodpecker-settings.yaml#settings.trusted"));
    assert!(!report.contains("#repo"));
    assert_eq!(read(root, "woodpecker-settings.yaml"), local);
    let applied = "repo:\n  name: jruz/project\nsettings:\n  trusted: true\n";
    write_all(root, &[("woodpecker-settings.yaml", applied)]);
    let output = run(root, origin, &["check"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "in sync\n");
}

#[test]
fn reports_mixed_drift_and_limits_review_to_review_mode() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "check:\n    just lint\n")]);
    commit_changes(&template);
    let checked = run(root, origin, &["check"]);
    assert!(!checked.status.success());
    assert_eq!(
        stdout(&checked),
        "CHANGED LICENSE\nMISSING scripts/lib/log.ts\nCHANGED package.json\nREVIEW justfile\n"
    );
    let revision = template_revision(&remotes);
    let config = project_file(&revision, "\"LICENSE\"");
    write_all(root, &[("template-sync.json", &config)]);
    let reviewed = run(root, origin, &["check", "--review"]);
    assert!(reviewed.status.success(), "{}", stderr(&reviewed));
    let report = stdout(&reviewed);
    assert!(report.contains("REVIEW LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n"));
    assert!(report.contains("REVIEW justfile\n--- project/justfile\n+++ template/justfile\n"));
    assert!(!report.contains("package.json"));
    assert!(!report.contains("scripts/lib/log.ts"));
}

#[test]
fn review_succeeds_when_only_automatic_files_differ() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    write_all(root, &[("justfile", "check:\n")]);
    let checked = run(root, origin, &["check"]);
    assert!(!checked.status.success());
    assert_eq!(
        stdout(&checked),
        "CHANGED LICENSE\nMISSING scripts/lib/log.ts\nCHANGED package.json\n"
    );
    let reviewed = run(root, origin, &["check", "--review"]);
    assert!(reviewed.status.success(), "{}", stderr(&reviewed));
    assert_eq!(stdout(&reviewed), "no review differences\n");
}

#[test]
fn review_needs_neither_automatic_project_files_nor_the_recorded_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let config = project_file("unavailable", "");
    write_all(root, &[("template-sync.json", &config)]);
    let package = root.join("package.json");
    std::fs::remove_file(package).expect("remove automatic package file");
    let reviewed = run(root, origin, &["check", "--review"]);
    assert!(reviewed.status.success(), "{}", stderr(&reviewed));
    assert!(stdout(&reviewed).contains("REVIEW justfile\n--- project/justfile\n"));
}

#[test]
fn reviews_template_changes_since_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let pulled = run(root, origin, &["pull"]);
    assert!(pulled.status.success(), "{}", stderr(&pulled));
    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "check:\n    just lint\n")]);
    commit_changes(&template);
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "REVIEW justfile\n");
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(
        stdout(&preview),
        "REVIEW justfile\n--- base/justfile\n+++ template/justfile\n@@ -1 +1,2 @@\n check:\n+    just lint\n"
    );
}

#[test]
fn reviews_local_differences_after_pull_without_writing_or_failing() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let revision = template_revision(&remotes);
    let config = project_file(&revision, "\"LICENSE\"");
    write_all(root, &[("template-sync.json", &config)]);
    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "check:\n    just lint\n")]);
    commit_changes(&template);
    let pulled = run(root, origin, &["pull"]);
    assert!(pulled.status.success(), "{}", stderr(&pulled));
    let baseline = read(root, "template-sync.json");
    let latest = template_revision(&remotes);
    assert!(baseline.contains(&latest));
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let reviewed = run(root, origin, &["check", "--review"]);
    assert!(reviewed.status.success(), "{}", stderr(&reviewed));
    let report = stdout(&reviewed);
    assert!(report.contains("REVIEW LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n"));
    assert!(report.contains("-old licence\n+licence\n"));
    assert!(report.contains("REVIEW justfile\n--- project/justfile\n+++ template/justfile\n"));
    assert!(report.contains("-    just test\n+    just lint\n"));
    assert_eq!(read(root, "LICENSE"), "old licence\n");
    assert_eq!(read(root, "justfile"), "check:\n    just test\n");
    assert_eq!(read(root, "template-sync.json"), baseline);
}

#[test]
fn explicit_review_handles_matching_and_missing_files() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let pulled = run(root, origin, &["pull"]);
    assert!(pulled.status.success(), "{}", stderr(&pulled));
    write_all(root, &[("justfile", "check:\n")]);
    let matching = run(root, origin, &["check", "--review"]);
    assert!(matching.status.success(), "{}", stderr(&matching));
    assert_eq!(stdout(&matching), "no review differences\n");
    let justfile = root.join("justfile");
    std::fs::remove_file(&justfile).expect("remove review file");
    let missing = run(root, origin, &["check", "--review"]);
    assert!(missing.status.success(), "{}", stderr(&missing));
    assert!(stdout(&missing).contains("REVIEW justfile\n--- project/justfile\n"));
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), "nothing to update\n");

    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "lint:\n    echo lint\n")]);
    commit_changes(&template);
    let changed = run(root, origin, &["check"]);
    assert!(changed.status.success(), "{}", stderr(&changed));
    assert_eq!(stdout(&changed), "REVIEW justfile\n");
    let upstream_diff = run(root, origin, &["pull", "--dry-run"]);
    assert!(upstream_diff.status.success(), "{}", stderr(&upstream_diff));
    assert_eq!(
        stdout(&upstream_diff),
        "REVIEW justfile\n--- base/justfile\n+++ template/justfile\n@@ -1 +1,2 @@\n-check:\n+lint:\n+    echo lint\n"
    );
    assert!(!justfile.exists());
}

#[test]
fn rejects_object_merge_entries() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = serde_json::json!({
        "merge": [{ "path": "github-settings.json", "keys": ["labels"] }],
        "replace": [],
        "review": []
    });
    write_all(
        &template,
        &[
            ("template.json", &manifest.to_string()),
            ("github-settings.json", "{}"),
        ],
    );
    commit_changes(&template);
    let output = run(root, origin, &["check"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("invalid template.json"));
}

#[test]
fn refuses_to_copy_template_github_identity_into_missing_project_settings() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = serde_json::json!({
        "merge": ["github-settings.json"],
        "replace": [],
        "review": []
    });
    write_all(
        &template,
        &[
            ("template.json", &manifest.to_string()),
            ("github-settings.json", "{}"),
        ],
    );
    commit_changes(&template);
    let output = run(root, origin, &["check"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains(
        "missing project github-settings.json; run `github-settings pull`, commit github-settings.json, then retry template-sync"
    ));
    assert!(!root.join("github-settings.json").exists());
}

#[test]
fn rejects_unsupported_structured_merge_files() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["settings.json"],"replace":[],"review":[]}"#;
    write_all(
        &template,
        &[("template.json", manifest), ("settings.json", "{}")],
    );
    commit_changes(&template);
    let output = run(root, origin, &["check"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unsupported merge file: settings.json"));
}

#[test]
fn refuses_to_copy_missing_project_identity() {
    for path in ["Cargo.toml", "package.json", "woodpecker-settings.yaml"] {
        let remotes = remotes();
        let origin = remotes.path();
        let project = project(&remotes);
        let root = project.path();
        let template = template_directory(&remotes);
        let manifest = serde_json::json!({ "merge": [path], "replace": [], "review": [] });
        let target = root.join(path);
        if target.exists() {
            std::fs::remove_file(target).expect("remove package");
            commit_changes(root);
        }
        write_all(
            &template,
            &[
                ("template.json", &manifest.to_string()),
                (path, "template identity"),
            ],
        );
        commit_changes(&template);
        for arguments in [&["check"][..], &["pull"][..], &["pull", "--dry-run"][..]] {
            let output = run(root, origin, arguments);
            assert!(!output.status.success());
            assert!(stderr(&output).contains(&format!("missing project {path}")));
            assert!(!root.join(path).exists());
        }
    }
}

#[test]
fn reports_missing_project_file() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let file = root.join("template-sync.json");
    std::fs::remove_file(file).expect("remove project file");
    let output = run(root, origin, &["check"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("error: project not initialized, run template-sync init"));
}

#[test]
fn reports_unreachable_template() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    std::fs::remove_dir_all(&template).expect("remove template");
    let output = run(root, origin, &["check"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("git clone"));
}
