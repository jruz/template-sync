use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::Output;

use crate::utils::binary::{command, run, stderr, stdout};
use crate::utils::env;
use crate::utils::fixtures::{
    commit_changes, git, read, remotes, template_directory, template_revision, write_all,
};

const OPTIONS: [&str; 11] = [
    "--owner",
    "jruz",
    "--template",
    "typescript",
    "--visibility",
    "private",
    "--description",
    "Fixture project",
    "--topics",
    "",
    "--non-interactive",
];

const WOODPECKER_SETTINGS: &str = "\
repo:
  name: jruz/template-ts
settings:
  visibility: private
secrets:
  GITHUB_TOKEN:
    data: ENC[fixture-token]
    events: [tag, manual]
    images: [release-image]
";

fn fake_workflow(root: &Path) {
    let script = r#"#!/bin/sh
set -eu
printf '%s %s\n' "${0##*/}" "$*" >> "$NEW_FIXTURE/calls"
case "${0##*/}:$1" in
    gh:repo) git clone --bare "$NEW_FIXTURE/template-ts.git" "$NEW_FIXTURE/project.git" ;;
    nix:develop) printf '%s\n' "$PWD" > "$NEW_FIXTURE/setup-directory" ;;
    github-settings:plan) echo 'GitHub settings are up to date' ;;
    woodpecker-settings:plan) echo 'No changes needed. Configuration is up to date.' ;;
    woodpecker-cli:repo)
        if [ "$2" = secret ] && [ ! -f "$NEW_FIXTURE/missing" ]; then echo GITHUB_TOKEN; fi
        if [ "$2" = sync ]; then printf '%s\n' 'jruz/project 123 false'; fi ;;
    woodpecker-settings:apply)
        cp woodpecker-settings.yaml "$NEW_FIXTURE/applied-woodpecker-settings.yaml" ;;
esac
"#;
    for tool in [
        "gh",
        "github-settings",
        "nix",
        "woodpecker-cli",
        "woodpecker-settings",
    ] {
        let path = root.join(tool);
        std::fs::write(&path, script).expect("write fake helper");
        let permissions = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(path, permissions).expect("make helper executable");
    }
}

fn create(root: &Path) -> Output {
    create_with(root, &[])
}

fn create_with(root: &Path, flags: &[&str]) -> Output {
    let cwd = root.join("project");
    std::fs::create_dir_all(&cwd).expect("project directory");
    let path = env::path();
    let location = root.display();
    command(&cwd, root)
        .env("PATH", format!("{location}:{path}"))
        .env("NEW_FIXTURE", root)
        .env("GIT_CONFIG_COUNT", "2")
        .env(
            "GIT_CONFIG_KEY_1",
            format!("url.file://{location}/.insteadOf"),
        )
        .env("GIT_CONFIG_VALUE_1", "git@github.com:jruz/")
        .args(["new", "--yes"])
        .args(flags)
        .args(OPTIONS)
        .output()
        .expect("run CLI")
}

fn workflow(settings: &str) -> tempfile::TempDir {
    let remotes = remotes();
    let root = remotes.path();
    let template = template_directory(&remotes);
    write_all(
        &template,
        &[
            (
                "github-settings.json",
                r#"{"settings":{"allow_auto_merge":true},"branch_protection":{},"security":{"vulnerability-alerts":true}}"#,
            ),
            ("woodpecker-settings.yaml", settings),
        ],
    );
    commit_changes(&template);
    fake_workflow(root);
    remotes
}

#[test]
fn creates_tracks_and_pushes_project_with_woodpecker() {
    let remotes = workflow(WOODPECKER_SETTINGS);
    let root = remotes.path();
    let created = create(root);
    assert!(created.status.success(), "{}", stderr(&created));
    assert!(stdout(&created).contains("Woodpecker: enabled"));
    let project = root.join("project");
    let manifest = read(&project, "template-sync.json");
    assert!(manifest.contains(&template_revision(&remotes)));
    assert!(!manifest.contains("woodpecker-settings.yaml"));
    let github = read(&project, "github-settings.json");
    assert!(github.contains("\"branch_protection\": null"));
    assert!(github.contains("\"allow_auto_merge\": false"));
    assert!(github.contains("\"vulnerability_alerts\": true"));
    let woodpecker = read(&project, "woodpecker-settings.yaml");
    assert!(woodpecker.contains("name: jruz/project"));
    let expected = WOODPECKER_SETTINGS.replace("jruz/template-ts", "jruz/project");
    let expected: serde_json::Value = serde_norway::from_str(&expected).expect("expected settings");
    let actual: serde_json::Value = serde_norway::from_str(&woodpecker).expect("project settings");
    assert_eq!(actual, expected);
    assert_eq!(read(root, "applied-woodpecker-settings.yaml"), woodpecker);
    let remote = root.join("project.git");
    assert_eq!(git(&remote, &["show", "HEAD:template-sync.json"]), manifest);
    assert_eq!(
        git(&remote, &["show", "HEAD:woodpecker-settings.yaml"]),
        woodpecker
    );
    let calls = read(root, "calls");
    assert_eq!(
        read(root, "setup-directory").trim(),
        project.display().to_string()
    );
    let setup = calls
        .find("nix develop --no-update-lock-file --command just setup\n")
        .expect("setup call");
    let activate = calls
        .find("woodpecker-cli repo add 123\n")
        .expect("Woodpecker activation");
    assert!(setup < activate);
    assert!(calls.contains(
        "nix run nixpkgs#oxfmt -- --write github-settings.json woodpecker-settings.yaml \
         template-sync.json README.md package.json\n"
    ));
    assert!(calls.contains("woodpecker-settings apply\n"));
    assert!(calls.contains("github-settings push\n"));
    let duplicate = create(root);
    assert!(!duplicate.status.success());
    assert!(stderr(&duplicate).contains("requires an empty directory"));
    assert_eq!(read(root, "calls"), calls);
}

#[test]
fn creates_here_without_publishing_plan() {
    let remotes = workflow(WOODPECKER_SETTINGS);
    let root = remotes.path();
    let project = root.join("project");
    std::fs::create_dir_all(&project).expect("project");
    write_all(&project, &[("PLAN.md", "local")]);
    let output = create(root);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("Secrets: verified GITHUB_TOKEN"));
    assert_eq!(
        git(&project, &["rev-parse", "--is-bare-repository"]),
        "false\n"
    );
    assert_eq!(read(&project, "PLAN.md"), "local");
    assert_eq!(git(&project, &["ls-files", "PLAN.md"]), "");
    let calls = read(root, "calls");
    let duplicate = create(root);
    assert!(stderr(&duplicate).contains("requires an empty directory"));
    assert_eq!(read(root, "calls"), calls);
}

#[test]
fn creates_bare_repository_with_tracking_main_worktree() {
    let remotes = workflow(WOODPECKER_SETTINGS);
    let root = remotes.path();
    let template = template_directory(&remotes);
    git(&template, &["branch", "-M", "main"]);
    let project = root.join("project");
    write_all(&project, &[("PLAN.md", "local")]);
    let output = create_with(root, &["--bare"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(read(&project, "PLAN.md"), "local");
    assert_eq!(
        git(&project, &["rev-parse", "--is-bare-repository"]),
        "true\n"
    );
    assert!(!project.join("template-sync.json").exists());
    let main = project.join("main");
    assert_eq!(
        git(&main, &["rev-parse", "--git-common-dir"]).trim(),
        project.join(".git").display().to_string()
    );
    assert_eq!(
        git(&main, &["status", "--short", "--branch"]),
        "## main...origin/main\n"
    );
    let path = main.display();
    assert!(stdout(&output).contains(&format!("Clone: {path}\n")));
    assert_eq!(read(root, "setup-directory").trim(), path.to_string());
    let remote = root.join("project.git");
    assert_eq!(
        git(&remote, &["show", "main:template-sync.json"]),
        read(&main, "template-sync.json")
    );
}

#[test]
fn rejects_missing_remote_secret_after_successful_apply() {
    let remotes = workflow(WOODPECKER_SETTINGS);
    let root = remotes.path();
    write_all(root, &[("missing", "")]);
    let output = create(root);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("missing Woodpecker secret: GITHUB_TOKEN"));
}

#[test]
fn preserves_secrets_and_reviews_visibility_changes() {
    let settings = WOODPECKER_SETTINGS.replace("visibility: private", "visibility: public");
    let remotes = workflow(&settings);
    let root = remotes.path();
    let created = create(root);
    assert!(created.status.success(), "{}", stderr(&created));
    let project = root.join("project");
    let manifest = read(&project, "template-sync.json");
    assert!(manifest.contains("woodpecker-settings.yaml"));
    let expected = WOODPECKER_SETTINGS.replace("jruz/template-ts", "jruz/project");
    let expected: serde_json::Value = serde_norway::from_str(&expected).expect("expected settings");
    let applied = read(root, "applied-woodpecker-settings.yaml");
    let actual: serde_json::Value = serde_norway::from_str(&applied).expect("applied settings");
    assert_eq!(actual, expected);
}

#[test]
fn creates_projects_without_template_secrets() {
    let base = "repo:\n  name: jruz/template-ts\nsettings:\n  visibility: private\n";
    for secrets in ["", "secrets: {}\n"] {
        let settings = format!("{base}{secrets}");
        let remotes = workflow(&settings);
        let root = remotes.path();
        let created = create(root);
        assert!(created.status.success(), "{}", stderr(&created));
        let project = root.join("project");
        let manifest = read(&project, "template-sync.json");
        assert!(!manifest.contains("woodpecker-settings.yaml"));
        let expected = settings.replace("jruz/template-ts", "jruz/project");
        let expected: serde_json::Value =
            serde_norway::from_str(&expected).expect("expected settings");
        let applied = read(root, "applied-woodpecker-settings.yaml");
        let actual: serde_json::Value = serde_norway::from_str(&applied).expect("applied settings");
        assert_eq!(actual, expected);
    }
}

#[test]
fn requires_flags_and_approval_without_a_terminal() {
    let workspace = tempfile::Builder::new()
        .prefix("project")
        .tempdir()
        .expect("temporary directory");
    let root = workspace.path();
    let missing = run(root, root, &["new", "--non-interactive", "--yes"]);
    assert!(!missing.status.success());
    assert!(stderr(&missing).contains("missing --owner"));
    let not_approved = command(root, root)
        .arg("new")
        .args(OPTIONS)
        .output()
        .expect("run CLI");
    assert!(!not_approved.status.success());
    assert!(stderr(&not_approved).contains("pass --yes"));
    for path in [".", "project"] {
        let rejected = run(root, root, &["new", path]);
        assert!(!rejected.status.success());
        assert!(stderr(&rejected).contains("unexpected argument"));
    }
    assert!(!root.join("project").exists());
}
