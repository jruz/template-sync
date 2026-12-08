use crate::utils::binary::{run, stderr, stdout};

#[test]
fn lists_commands() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path();
    let output = run(root, root, &["--help"]);
    assert!(output.status.success());
    let help = stdout(&output);
    assert!(help.lines().any(|line| {
        let entry = line.trim_start();
        entry.starts_with("check ") && entry.ends_with("List affected files by status")
    }));
    assert!(
        ["check", "pull", "update-repositories", "version"]
            .iter()
            .all(|command| help.contains(command))
    );
    assert!(
        !help
            .lines()
            .any(|line| line.trim_start().starts_with("update "))
    );
}

#[test]
fn rejects_the_removed_update_command() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path();
    let output = run(root, root, &["update"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unrecognized subcommand 'update'"));
}

#[test]
fn describes_check_and_drift() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path();
    let output = run(root, root, &["check", "--help"]);
    assert!(output.status.success());
    let help = stdout(&output);
    assert!(help.starts_with("List affected files by status\n"));
    assert!(
        help.contains(
            "--drift  Show all local differences from the current template without merging"
        )
    );
    assert!(!help.contains("--review"));
}

#[test]
fn rejects_the_removed_review_flag() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let root = directory.path();
    let output = run(root, root, &["check", "--review"]);
    assert!(!output.status.success());
    assert!(stderr(&output).contains("unexpected argument '--review'"));
}
