use crate::utils::binary::{command, run, stderr, stdout};
use crate::utils::env;
use crate::utils::fixtures::{
    commit_changes, git, project, project_file, read, remotes, template_directory,
    template_revision, write_all,
};

const FAILING_BIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/failing");

#[test]
fn first_pull_conforms_to_the_recorded_typescript_template() {
    let remotes = remotes();
    let origin = remotes.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":[".oxlintrc.json","justfile"],"replace":[],"review":[]}"#;
    let justfile = "check:\n    just ts::check\n\ntest:\n    just ts::test\n";
    let lint = r#"{"$schema":"schema.json","extends":["./.oxlintrc.base.json"]}"#;
    write_all(
        &template,
        &[
            ("template.json", manifest),
            ("justfile", justfile),
            (".oxlintrc.json", lint),
        ],
    );
    commit_changes(&template);
    let project = project(&remotes);
    let root = project.path();
    let plugin = r#"{"jsPlugins":["./.oxlint/project/plugin.ts"]}"#;
    let local = "check:\n    just ts::check\n    just css-check\n\ncss-check:\n    echo css\n";
    write_all(root, &[(".oxlintrc.json", plugin), ("justfile", local)]);
    commit_changes(root);

    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    let recipes = read(root, "justfile");
    assert!(recipes.starts_with(local));
    assert!(recipes.contains("test:\n    just ts::test\n"));
    let actual = read(root, ".oxlintrc.json");
    assert!(actual.contains("./.oxlintrc.base.json"));
    assert!(actual.contains("./.oxlint/project/plugin.ts"));
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
}

#[test]
fn writes_project_and_keeps_review_files() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "check:\n    just lint\n")]);
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    let output = stdout(&updated);
    assert!(output.starts_with(
        "OVERWRITTEN (2)\n  LICENSE\n  scripts/lib/log.ts\n\nMODIFIED (1)\n  package.json\n\nREVIEW justfile\n"
    ));
    assert!(output.ends_with(&format!("REVIEW (1)\n  justfile\n\nrevision {revision}\n")));
    assert!(!output.contains("CHANGED"));
    assert!(!output.contains("MISSING"));
    assert_eq!(read(root, "LICENSE"), "licence\n");
    assert_eq!(read(root, "scripts/lib/log.ts"), "export {};\n");
    assert_eq!(
        read(root, "package.json"),
        "{\n  \"name\": \"project\",\n  \"devDependencies\": {\n    \"oxlint\": \"1.0.0\"\n  },\n  \"scripts\": {\n    \"lint\": \"oxlint\"\n  }\n}\n"
    );
    assert_eq!(read(root, "justfile"), "check:\n    just test\n");
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success());
}

#[test]
fn syncs_github_policy_and_preserves_repository_settings() {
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
    let policy = serde_json::json!({
        "repository": "jruz/template-rs",
        "settings": {
            "description": "template", "private": false, "is_template": true,
            "allow_auto_merge": true, "allow_merge_commit": false,
            "delete_branch_on_merge": true, "default_branch": "main"
        },
        "topics": { "names": ["rust"] },
        "branch_protection": {
            "enforce_admins": false,
            "required_status_checks": { "strict": true, "contexts": ["ci/woodpecker/pr/check"] }
        },
        "actions": { "enabled": false },
        "security": { "vulnerability-alerts": true },
        "labels": [{ "name": "bugs", "color": "d73a4a" }]
    });
    let current = serde_json::json!({
        "repository": "jruz/project",
        "settings": {
            "description": "project", "private": true, "is_template": false,
            "allow_auto_merge": false, "allow_merge_commit": true,
            "delete_branch_on_merge": false, "default_branch": "develop"
        },
        "topics": { "names": ["project"] },
        "branch_protection": { "enforce_admins": true },
        "actions": { "enabled": true },
        "security": { "vulnerability-alerts": false },
        "labels": [{ "name": "custom", "color": "ffffff" }]
    });
    write_all(root, &[("github-settings.json", &current.to_string())]);
    commit_changes(root);
    write_all(
        &template,
        &[
            ("template.json", &manifest.to_string()),
            ("github-settings.json", &policy.to_string()),
        ],
    );
    commit_changes(&template);
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    assert_eq!(
        read(origin, "nix-calls"),
        "run nixpkgs#oxfmt -- --write .\n"
    );
    let text = read(root, "github-settings.json");
    let actual: serde_json::Value = serde_json::from_str(&text).expect("GitHub settings");
    let mut expected = current;
    *expected.get_mut("settings").expect("project settings") = serde_json::json!({
        "description": "project", "private": true, "is_template": false,
        "allow_auto_merge": true, "allow_merge_commit": false,
        "delete_branch_on_merge": true, "default_branch": "main"
    });
    *expected.get_mut("security").expect("security") =
        serde_json::json!({"vulnerability_alerts": true});
    for key in ["branch_protection", "actions", "labels"] {
        *expected.get_mut(key).expect("project policy key") =
            policy.get(key).expect("template policy key").clone();
    }
    assert_eq!(actual, expected);
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
}

#[test]
fn syncs_cargo_tables_and_preserves_project_entries() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["Cargo.toml"],"replace":[],"review":[]}"#;
    let policy = "[package]\nname = \"template\"\n[dependencies]\nclap = \"=2.0.0\"\n[build-dependencies]\nthiserror = \"=2.0.0\"\n[lints.clippy]\nshared = \"deny\"\n[profile.release]\nlto = true\n";
    let current = "[package]\nname = \"project\"\n[dependencies]\nclap = \"=1.0.0\"\n[lints.clippy]\ncustom = \"allow\"\n";
    write_all(root, &[("Cargo.toml", current)]);
    commit_changes(root);
    write_all(
        &template,
        &[("template.json", manifest), ("Cargo.toml", policy)],
    );
    commit_changes(&template);
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    let report = stdout(&preview);
    assert!(
        report.contains("CHANGED Cargo.toml\n--- project/Cargo.toml\n+++ template/Cargo.toml\n")
    );
    assert!(report.contains("+lto = true\n"));
    assert_eq!(read(root, "Cargo.toml"), current);
    let drift = run(root, origin, &["check"]);
    assert!(!drift.status.success());
    assert_eq!(stdout(&drift), "CHANGED Cargo.toml\n");
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    let actual = read(root, "Cargo.toml");
    assert!(actual.contains("name = \"project\""));
    assert!(actual.contains("clap = \"=1.0.0\""));
    assert!(actual.contains("thiserror = \"=2.0.0\""));
    assert!(actual.contains("custom = \"allow\""));
    assert!(actual.contains("shared = \"deny\""));
    assert!(actual.contains("lto = true"));
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
}

#[test]
fn recommends_exporting_missing_woodpecker_settings() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    write_all(
        &template,
        &[
            (
                "template.json",
                r#"{"merge":["woodpecker-settings.yaml"],"replace":[],"review":[]}"#,
            ),
            (
                "woodpecker-settings.yaml",
                "repo:\n  name: jruz/template-ts\n",
            ),
        ],
    );
    commit_changes(&template);
    for arguments in [&["check"][..], &["pull", "--dry-run"][..]] {
        let output = run(root, origin, arguments);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains(
                "missing project woodpecker-settings.yaml; run `woodpecker-settings init`"
            )
        );
    }
    assert!(!root.join("woodpecker-settings.yaml").exists());
}

#[test]
fn syncs_all_woodpecker_settings_except_repo() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["woodpecker-settings.yaml"],"replace":[],"review":[]}"#;
    let policy = "repo:\n  name: jruz/template-rs\nsettings:\n  timeout: 60\n  trusted: false\nsecrets:\n  GITHUB_TOKEN:\n    data: encrypted-template\n    events: [tag]\n";
    let current = "repo:\n  name: jruz/project\nsettings:\n  timeout: 10\n  trusted: true\n  custom: true\nsecrets:\n  GITHUB_TOKEN:\n    data: encrypted-project\n    events: [push]\n  CUSTOM:\n    data: encrypted-custom\ncustom: true\n";
    write_all(root, &[("woodpecker-settings.yaml", current)]);
    commit_changes(root);
    write_all(
        &template,
        &[
            ("template.json", manifest),
            ("woodpecker-settings.yaml", policy),
        ],
    );
    commit_changes(&template);
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    let report = stdout(&preview);
    assert!(report.contains("CHANGED woodpecker-settings.yaml\n--- project/woodpecker-settings.yaml\n+++ template/woodpecker-settings.yaml\n"));
    assert!(report.contains("+  timeout: 60\n"));
    assert_eq!(read(root, "woodpecker-settings.yaml"), current);
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    assert_eq!(
        read(origin, "nix-calls"),
        "run nixpkgs#oxfmt -- --write .\n"
    );
    let actual = read(root, "woodpecker-settings.yaml");
    let actual: serde_json::Value = serde_norway::from_str(&actual).expect("CI settings");
    let timeout: u32 = 60;
    let expected = serde_json::json!({
        "repo": { "name": "jruz/project" },
        "settings": { "timeout": timeout, "trusted": false },
        "secrets": { "GITHUB_TOKEN": { "data": "encrypted-template", "events": ["tag"] } }
    });
    assert_eq!(actual, expected);
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
}

#[test]
fn records_template_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    write_all(&template, &[("README.md", "template\n")]);
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    assert!(read(root, "template-sync.json").contains(&revision));
}

#[test]
fn restores_manifest_when_formatting_fails() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let recorded = read(root, "template-sync.json");
    let template = template_directory(&remotes);
    write_all(&template, &[("README.md", "template\n")]);
    commit_changes(&template);
    let revision = template_revision(&remotes);
    let path = env::path();
    let updated = command(root, origin)
        .env("PATH", format!("{FAILING_BIN}:{path}"))
        .arg("pull")
        .output()
        .expect("run CLI");
    assert!(!updated.status.success());
    assert!(stderr(&updated).contains("nix failed"));
    assert!(read(origin, "nix-calls").contains(&revision));
    assert_eq!(read(root, "template-sync.json"), recorded);
}

#[test]
fn deletes_files_the_template_removed_since_revision() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    write_all(root, &[("scripts/lib/log.ts", "export {};\n")]);
    commit_changes(root);
    let template = template_directory(&remotes);
    git(&template, &["rm", "--quiet", "scripts/lib/log.ts"]);
    write_all(&template, &[("scripts/lib/run.ts", "export {};\n")]);
    commit_changes(&template);
    let checked = run(root, origin, &["check"]);
    assert!(!checked.status.success());
    assert!(
        stdout(&checked)
            .lines()
            .any(|line| line == "REMOVED scripts/lib/log.ts")
    );
    let previewed = run(root, origin, &["pull", "--dry-run"]);
    assert!(previewed.status.success(), "{}", stderr(&previewed));
    assert!(stdout(&previewed).contains(
        "REMOVED scripts/lib/log.ts\n--- project/scripts/lib/log.ts\n+++ template/scripts/lib/log.ts\n@@ -1 +0,0 @@\n-export {};\n"
    ));
    assert_eq!(read(root, "scripts/lib/log.ts"), "export {};\n");
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    let output = stdout(&updated);
    assert!(output.contains("OVERWRITTEN (2)\n  LICENSE\n  scripts/lib/run.ts\n"));
    assert!(output.contains("DELETED (1)\n  scripts/lib/log.ts\n"));
    assert!(!output.contains("REMOVED"));
    assert!(!root.join("scripts/lib/log.ts").exists());
    assert_eq!(read(root, "scripts/lib/run.ts"), "export {};\n");
}

#[test]
fn dry_run_shows_automatic_and_upstream_diffs_without_writing() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let template = template_directory(&remotes);
    write_all(&template, &[("justfile", "check:\n    just lint\n")]);
    commit_changes(&template);
    let baseline = read(root, "template-sync.json");
    let output = run(root, origin, &["pull", "--dry-run"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report = stdout(&output);
    assert!(report.contains("CHANGED LICENSE\n--- project/LICENSE\n+++ template/LICENSE\n@@ -1 +1 @@\n-old licence\n+licence\n"));
    assert!(report.contains("MISSING scripts/lib/log.ts\n--- project/scripts/lib/log.ts\n+++ template/scripts/lib/log.ts\n@@ -0,0 +1 @@\n+export {};\n"));
    assert!(
        report.contains(
            "CHANGED package.json\n--- project/package.json\n+++ template/package.json\n"
        )
    );
    assert!(report.contains("-    \"lint\": \"lint-old\"\n+    \"lint\": \"oxlint\"\n"));
    assert!(report.contains("REVIEW justfile\n--- base/justfile\n+++ template/justfile\n"));
    assert!(report.contains("+    just lint\n"));
    assert!(!report.contains("just test"));
    assert_eq!(read(root, "template-sync.json"), baseline);
    assert_eq!(git(root, &["status", "--porcelain"]), "");
    assert!(!origin.join("nix-calls").exists());
}

#[test]
fn dry_run_diffs_compact_json_only_when_the_merge_changes_it() {
    let remotes = remotes();
    let origin = remotes.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["package.json"],"replace":[],"review":[]}"#;
    write_all(&template, &[("template.json", manifest)]);
    commit_changes(&template);
    let project = project(&remotes);
    let root = project.path();
    let local = "{\"devDependencies\":{\"oxlint\":\"1.0.0\"},\"scripts\":{\"lint\":\"oxlint\"}}\n";
    write_all(root, &[("package.json", local)]);
    commit_changes(root);
    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), "nothing to update\n");

    let upstream = r#"{"devDependencies":{"oxlint":"2.0.0"},"scripts":{"lint":"oxlint --fix"}}"#;
    write_all(&template, &[("package.json", upstream)]);
    commit_changes(&template);
    let planned = run(root, origin, &["pull", "--dry-run"]);
    assert!(planned.status.success(), "{}", stderr(&planned));
    let report = stdout(&planned);
    let hunk = format!("@@ -1 +1,8 @@\n-{local}+{{\n");
    assert!(report.contains(&hunk));
    assert!(report.contains("+    \"oxlint\": \"1.0.0\"\n"));
    assert!(report.contains("+    \"lint\": \"oxlint --fix\"\n"));
    assert_eq!(read(root, "package.json"), local);
    assert_eq!(git(root, &["status", "--porcelain"]), "");
}

#[test]
fn version_only_package_drift_needs_no_update() {
    let remotes = remotes();
    let origin = remotes.path();
    let template = template_directory(&remotes);
    let manifest = r#"{"merge":["package.json"],"replace":[],"review":[]}"#;
    let upstream =
        r#"{"dependencies":{"lib":"2"},"devDependencies":{"lint":"2"},"engines":{"node":"24"}}"#;
    write_all(
        &template,
        &[("template.json", manifest), ("package.json", upstream)],
    );
    commit_changes(&template);
    let project = project(&remotes);
    let root = project.path();
    let local = r#"{"dependencies":{"lib":"^1"},"devDependencies":{"lint":"^1"},"engines":{"node":">=22"}}"#;
    write_all(root, &[("package.json", local)]);
    commit_changes(root);

    let checked = run(root, origin, &["check"]);
    assert!(checked.status.success(), "{}", stderr(&checked));
    assert_eq!(stdout(&checked), "in sync\n");
    let preview = run(root, origin, &["pull", "--dry-run"]);
    assert!(preview.status.success(), "{}", stderr(&preview));
    assert_eq!(stdout(&preview), "nothing to update\n");
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    assert!(stdout(&updated).starts_with("nothing to update\n"));
    assert_eq!(read(root, "package.json"), local);
}

#[test]
fn keeps_files_the_project_reviews() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    let revision = template_revision(&remotes);
    let reviewing = project_file(&revision, "\"LICENSE\"");
    write_all(root, &[("template-sync.json", &reviewing)]);
    let updated = run(root, origin, &["pull"]);
    assert!(updated.status.success(), "{}", stderr(&updated));
    assert_eq!(read(root, "LICENSE"), "old licence\n");
}

#[test]
fn refuses_uncommitted_targets() {
    let remotes = remotes();
    let origin = remotes.path();
    let project = project(&remotes);
    let root = project.path();
    write_all(root, &[("LICENSE", "edited\n")]);
    let updated = run(root, origin, &["pull"]);
    assert!(!updated.status.success());
    assert!(stderr(&updated).contains("uncommitted changes in template targets"));
    assert_eq!(read(root, "LICENSE"), "edited\n");
}
