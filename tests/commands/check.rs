use crate::utils::binary::{run, stderr, stdout};
use crate::utils::fixtures::{
    commit_changes, project, project_file, read, remotes, template_directory, template_revision,
    write_all,
};

#[test]
fn drift_includes_woodpecker_policy_and_repository_identity() {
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
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    assert_eq!(
        stdout(&drift),
        "REVIEW woodpecker-settings.yaml\n--- project/woodpecker-settings.yaml\n+++ template/woodpecker-settings.yaml\n@@ -1,4 +1,4 @@\n repo:\n-  name: jruz/project\n+  name: jruz/template-rs\n settings:\n   trusted: false\n"
    );
    let updated = "repo:\n  name: jruz/renamed-template\nsettings:\n  trusted: true\n";
    write_all(&template, &[("woodpecker-settings.yaml", updated)]);
    commit_changes(&template);
    let changed = run(root, origin, &["check"]);
    assert!(changed.status.success(), "{}", stderr(&changed));
    assert_eq!(stdout(&changed), "REVIEW woodpecker-settings.yaml\n");
    let upstream_drift = run(root, origin, &["check", "--drift"]);
    assert!(
        upstream_drift.status.success(),
        "{}",
        stderr(&upstream_drift)
    );
    let report = stdout(&upstream_drift);
    assert!(
        report.contains("REVIEW woodpecker-settings.yaml\n--- project/woodpecker-settings.yaml\n+++ template/woodpecker-settings.yaml\n")
    );
    assert!(report.contains("-  name: jruz/project\n+  name: jruz/renamed-template\n"));
    assert!(report.contains("-  trusted: false\n+  trusted: true\n"));
    assert_eq!(read(root, "woodpecker-settings.yaml"), local);
    let applied = "repo:\n  name: jruz/project\nsettings:\n  trusted: true\n";
    write_all(root, &[("woodpecker-settings.yaml", applied)]);
    let output = run(root, origin, &["check"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "in sync\n");
}

#[test]
fn drift_reports_all_strategies_and_project_review_overrides() {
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
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    let report = stdout(&drift);
    assert!(report.contains("REVIEW LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n"));
    assert!(report.contains("REVIEW justfile\n--- project/justfile\n+++ template/justfile\n"));
    assert!(
        report.contains(
            "CHANGED package.json\n--- project/package.json\n+++ template/package.json\n"
        )
    );
    assert!(report.contains("MISSING scripts/lib/log.ts\n--- project/scripts/lib/log.ts\n+++ template/scripts/lib/log.ts\n@@ -0,0 +1 @@\n+export {};\n"));
}

#[test]
fn drift_succeeds_when_only_automatic_files_differ() {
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
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    let report = stdout(&drift);
    assert!(report.contains("CHANGED LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n@@ -1 +1 @@\n-old licence\n+licence\n"));
    assert!(
        report.contains(
            "CHANGED package.json\n--- project/package.json\n+++ template/package.json\n"
        )
    );
    assert!(report.contains("MISSING scripts/lib/log.ts\n"));
    assert!(!report.contains("REVIEW justfile"));
}

#[test]
fn drift_needs_neither_automatic_project_files_nor_the_recorded_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let config = project_file("unavailable", "");
    write_all(root, &[("template-sync.json", &config)]);
    let package = root.join("package.json");
    std::fs::remove_file(package).expect("remove automatic package file");
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    let report = stdout(&drift);
    assert!(report.contains("REVIEW justfile\n--- project/justfile\n"));
    assert!(report.contains("MISSING package.json\n--- project/package.json\n+++ template/package.json\n@@ -0,0 +1,8 @@\n+{\n"));
    assert!(report.contains("+    \"oxlint\": \"2.0.0\"\n"));
    assert!(!root.join("package.json").exists());
    assert_eq!(read(root, "template-sync.json"), config);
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
fn drift_reports_local_differences_after_pull_without_writing_or_failing() {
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
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    let report = stdout(&drift);
    assert!(report.contains("REVIEW LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n"));
    assert!(report.contains("-old licence\n+licence\n"));
    assert!(report.contains("REVIEW justfile\n--- project/justfile\n+++ template/justfile\n"));
    assert!(report.contains("-    just test\n+    just lint\n"));
    assert_eq!(read(root, "LICENSE"), "old licence\n");
    assert_eq!(read(root, "justfile"), "check:\n    just test\n");
    assert_eq!(read(root, "template-sync.json"), baseline);
}

#[test]
fn drift_handles_matching_and_missing_review_files() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let pulled = run(root, origin, &["pull"]);
    assert!(pulled.status.success(), "{}", stderr(&pulled));
    let template = template_directory(&remotes);
    let package = read(&template, "package.json");
    write_all(
        root,
        &[("justfile", "check:\n"), ("package.json", &package)],
    );
    let matching = run(root, origin, &["check", "--drift"]);
    assert!(matching.status.success(), "{}", stderr(&matching));
    assert_eq!(stdout(&matching), "no drift differences\n");
    let justfile = root.join("justfile");
    std::fs::remove_file(&justfile).expect("remove review file");
    let missing = run(root, origin, &["check", "--drift"]);
    assert!(missing.status.success(), "{}", stderr(&missing));
    assert_eq!(
        stdout(&missing),
        "REVIEW justfile\n--- project/justfile\n+++ template/justfile\n@@ -0,0 +1 @@\n+check:\n"
    );
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), "nothing to update\n");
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
fn drift_uses_only_current_managed_paths_without_loading_recorded_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":[],"replace":["new.txt"],"review":[]}"#;
    write_all(
        &template,
        &[
            ("template.json", manifest),
            ("new.txt", "new template file\n"),
        ],
    );
    commit_changes(&template);
    let config = project_file("unavailable", "");
    write_all(root, &[("template-sync.json", &config)]);
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    assert_eq!(
        stdout(&drift),
        "MISSING new.txt\n--- project/new.txt\n+++ template/new.txt\n@@ -0,0 +1 @@\n+new template file\n"
    );
    assert!(!root.join("new.txt").exists());
    assert_eq!(read(root, "template-sync.json"), config);
}

#[test]
fn drift_exposes_raw_package_identity_version_and_formatting() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["package.json"],"replace":[],"review":[]}"#;
    let upstream = "{\"name\":\"template\",\"version\":\"1.0.0\"}\n";
    let local = "{ \"name\": \"project\", \"version\": \"2.0.0\" }\n";
    write_all(
        &template,
        &[("template.json", manifest), ("package.json", upstream)],
    );
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let config = project_file(&revision, "");
    write_all(
        root,
        &[("template-sync.json", &config), ("package.json", local)],
    );
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    assert_eq!(
        stdout(&drift),
        format!(
            "CHANGED package.json\n--- project/package.json\n+++ template/package.json\n@@ -1 +1 @@\n-{local}+{upstream}"
        )
    );
    assert_eq!(read(root, "package.json"), local);
    assert_eq!(read(root, "template-sync.json"), config);
}

#[test]
fn drift_compares_malformed_managed_json_without_parsing() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["package.json"],"replace":[],"review":[]}"#;
    let upstream = "{ invalid template json\n";
    let local = "{ invalid project json\n";
    write_all(
        &template,
        &[("template.json", manifest), ("package.json", upstream)],
    );
    commit_changes(&template);
    write_all(root, &[("package.json", local)]);
    let baseline = read(root, "template-sync.json");
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    assert_eq!(
        stdout(&drift),
        "CHANGED package.json\n--- project/package.json\n+++ template/package.json\n@@ -1 +1 @@\n-{ invalid project json\n+{ invalid template json\n"
    );
    assert_eq!(read(root, "package.json"), local);
    assert_eq!(read(root, "template-sync.json"), baseline);
}

#[test]
fn drift_reveals_parallel_template_recipe_and_local_additions_at_current_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["justfile"],"replace":[],"review":[]}"#;
    let upstream = "test:\n    just parallel \\\n        ts::test \\\n        bun::test\n";
    let local = "test:\n    just ts::test\n    just bun::test\n    just nushell::test\n\ncustom:\n    echo project-only\n";
    write_all(
        &template,
        &[("template.json", manifest), ("justfile", upstream)],
    );
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let config = project_file(&revision, "");
    write_all(
        root,
        &[("template-sync.json", &config), ("justfile", local)],
    );
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let drift = run(root, origin, &["check", "--drift"]);
    assert!(drift.status.success(), "{}", stderr(&drift));
    assert_eq!(
        stdout(&drift),
        "CHANGED justfile\n--- project/justfile\n+++ template/justfile\n@@ -1,7 +1,4 @@\n test:\n-    just ts::test\n-    just bun::test\n-    just nushell::test\n-\n-custom:\n-    echo project-only\n+    just parallel \\\n+        ts::test \\\n+        bun::test\n"
    );
    assert_eq!(read(root, "justfile"), local);
    assert_eq!(read(root, "template-sync.json"), config);
    assert_eq!(read(&template, "justfile"), upstream);
    assert_eq!(template_revision(&remotes), revision);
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
