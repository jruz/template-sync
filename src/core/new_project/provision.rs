use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::project::{self, Project};
use super::scaffold;
use crate::core::formatter;
use crate::core::source;
use crate::libs::git;
use crate::utils::process;

#[derive(Debug, Clone, Copy)]
pub enum Layout {
    Bare,
    Standard,
}

#[derive(Debug)]
pub struct Prepared {
    destination: PathBuf,
    secrets: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} settings still differ after provisioning; run {1} plan")]
    Drift(&'static str, &'static str),
    #[error(transparent)]
    Formatter(#[from] formatter::Error),
    #[error(transparent)]
    Git(#[from] git::Error),
    #[error("invalid Woodpecker repository information for {0}")]
    InvalidRepo(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("missing Woodpecker secret: {0}")]
    MissingSecret(String),
    #[error("new requires an empty directory or only PLAN.md; found {0}")]
    Occupied(PathBuf),
    #[error("setup stopped; inspect {0} and {1} before retrying")]
    Partial(String, PathBuf, #[source] Box<Self>),
    #[error(transparent)]
    Process(#[from] process::Error),
    #[error(transparent)]
    Scaffold(#[from] scaffold::Error),
    #[error(transparent)]
    Source(#[from] source::Error),
    #[error("GitHub generated a different tree than the template snapshot")]
    TemplateChanged,
    #[error("Woodpecker did not discover {0}")]
    Undiscovered(String),
}

pub fn check_current(path: &Path) -> Result<(), Error> {
    for entry in path.read_dir()? {
        let entry = entry?;
        if entry.file_name() == "PLAN.md"
            && entry.path().is_file()
            && !entry.file_type()?.is_symlink()
        {
            continue;
        }
        let occupied = entry.path();
        let error = Error::Occupied(occupied);
        return Err(error);
    }
    Ok(())
}

pub fn destination(setup: &Prepared) -> &Path {
    &setup.destination
}

fn activate(root: &Path, repository: &str) -> Result<(), Error> {
    let format = "{{ .FullName }} {{ .ForgeRemoteID }} {{ .IsActive }}";
    let repos = process::run(
        "woodpecker-cli",
        &["repo", "sync", "--format", format],
        root,
    )?;
    let entry = repos.lines().find_map(|line| {
        let (name, fields) = line.split_once(' ')?;
        name.eq_ignore_ascii_case(repository).then_some(fields)
    });
    let repository = repository.to_owned();
    let Some(fields) = entry else {
        let error = Error::Undiscovered(repository);
        return Err(error);
    };
    let Some((id, active)) = fields.split_once(' ') else {
        let error = Error::InvalidRepo(repository);
        return Err(error);
    };
    match active {
        "true" => {}
        "false" if !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()) => {
            process::run("woodpecker-cli", &["repo", "add", id], root)?;
        }
        _ => {
            let error = Error::InvalidRepo(repository);
            return Err(error);
        }
    }
    Ok(())
}

pub fn settings_plans(root: &Path) -> Result<String, Error> {
    let github = process::run("github-settings", &["plan"], root)?;
    let woodpecker = process::run("woodpecker-settings", &["plan"], root)?;
    let plans = format!("GitHub settings:\n{github}\nWoodpecker settings:\n{woodpecker}");
    Ok(plans)
}

fn wait_for_branch(parent: &Path, remote: &str) -> Result<(), Error> {
    let arguments = ["ls-remote", "--exit-code", remote, "HEAD"];
    let mut attempts = 10_u8;
    let mut status = process::exit_code("git", &arguments, parent)?;
    while status == 2_i32 && attempts > 0 {
        let delay = Duration::from_secs(1);
        std::thread::sleep(delay);
        attempts -= 1;
        status = process::exit_code("git", &arguments, parent)?;
    }
    if status != 0_i32 {
        process::run("git", &arguments, parent)?;
    }
    Ok(())
}

fn setup_project(template: project::Template, root: &Path) -> Result<(), Error> {
    match template {
        project::Template::Rust => {
            process::run("just", &["setup"], root)?;
        }
        project::Template::Typescript => {
            process::run(
                "nix",
                &[
                    "develop",
                    "--no-update-lock-file",
                    "--command",
                    "just",
                    "setup",
                ],
                root,
            )?;
        }
    }
    Ok(())
}

fn clone_here(path: &Path, remote: &str) -> Result<(), Error> {
    let staging = tempfile::tempdir_in(path)?;
    let checkout = staging.path();
    process::run("git", &["clone", "--", remote, "."], checkout)?;
    for entry in checkout.read_dir()? {
        let entry = entry?;
        let name = entry.file_name();
        let target = path.join(name);
        if target.try_exists()? {
            let error = Error::Occupied(target);
            return Err(error);
        }
        let source = entry.path();
        std::fs::rename(source, target)?;
    }
    Ok(())
}

fn clone_bare(path: &Path, remote: &str) -> Result<(), Error> {
    process::run("git", &["clone", "--bare", "--", remote, ".git"], path)?;
    let fetch = "+refs/heads/*:refs/remotes/origin/*";
    process::run("git", &["config", "remote.origin.fetch", fetch], path)?;
    process::run("git", &["fetch", "origin"], path)?;
    process::run("git", &["worktree", "add", "main", "main"], path)?;
    let upstream = ["branch", "--set-upstream-to=origin/main", "main"];
    process::run("git", &upstream, path)?;
    Ok(())
}

fn checkout(path: &Path, repository: &str, layout: Layout) -> Result<PathBuf, Error> {
    let remote = format!("git@github.com:{repository}.git");
    wait_for_branch(path, &remote)?;
    let root = match layout {
        Layout::Standard => {
            clone_here(path, &remote)?;
            path.to_owned()
        }
        Layout::Bare => {
            clone_bare(path, &remote)?;
            path.join("main")
        }
    };
    let exclude = path.join(".git/info/exclude");
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(exclude)?;
    std::io::Write::write_all(&mut file, b"\n/PLAN.md\n")?;
    Ok(root)
}

fn clone_and_activate(
    project: &Project,
    destination: &Path,
    layout: Layout,
    repository: &str,
    revision: &str,
    tree: &str,
) -> Result<PathBuf, Error> {
    let root = checkout(destination, repository, layout)?;
    let path = root.as_path();
    let actual = process::run("git", &["show", "-s", "--format=%T", "HEAD"], path)?;
    if actual != tree {
        return Err(Error::TemplateChanged);
    }
    scaffold::write(path, project, revision)?;
    let mut files = vec![
        "github-settings.json",
        "woodpecker-settings.yaml",
        "template-sync.json",
        "README.md",
    ];
    let template = project::template(project);
    if matches!(template, project::Template::Typescript) {
        files.push("package.json");
    }
    formatter::files(path, &files)?;
    setup_project(template, path)?;
    activate(path, repository)?;
    Ok(root)
}

pub fn prepare(project: &Project, destination: PathBuf, layout: Layout) -> Result<Prepared, Error> {
    for helper in [
        "github-settings",
        "nix",
        "woodpecker-cli",
        "woodpecker-settings",
    ] {
        process::run(helper, &["--version"], &destination)?;
    }
    let template = project::template(project);
    let setup_tool = match template {
        project::Template::Rust => "just",
        project::Template::Typescript => "nix",
    };
    process::run(setup_tool, &["--version"], &destination)?;
    let template = project::template_repository(template);
    let checkout = source::clone(template)?;
    let revision = source::head(&checkout)?;
    let snapshot = checkout.path();
    let secrets = scaffold::secret_names(snapshot)?;
    let tree = process::run("git", &["show", "-s", "--format=%T", "HEAD"], snapshot)?;
    let repository = project::repository(project);
    let visibility = project::visibility(project);
    let visibility = format!("--{visibility}");
    process::run(
        "gh",
        &[
            "repo",
            "create",
            &repository,
            "--template",
            template,
            &visibility,
        ],
        &destination,
    )?;
    let destination =
        clone_and_activate(project, &destination, layout, &repository, &revision, &tree).map_err(
            |source| {
                let source = Box::new(source);
                Error::Partial(repository, destination, source)
            },
        )?;
    Ok(Prepared {
        destination,
        secrets,
    })
}

pub fn verify(setup: &Prepared, repository: &str) -> Result<String, Error> {
    let root = destination(setup);
    let args = [
        "repo",
        "secret",
        "ls",
        "--format",
        "{{ .Name }}",
        repository,
    ];
    let deployed = process::run("woodpecker-cli", &args, root)?;
    let local = scaffold::secret_names(root)?;
    for name in &setup.secrets {
        if !local.contains(name) || !deployed.lines().any(|entry| entry == name) {
            let name = name.clone();
            let error = Error::MissingSecret(name);
            return Err(error);
        }
    }
    let github = process::run("github-settings", &["plan"], root)?;
    if github != "GitHub settings are up to date" {
        let error = Error::Drift("GitHub", "github-settings");
        return Err(error);
    }
    let woodpecker = process::run("woodpecker-settings", &["plan"], root)?;
    if !woodpecker.ends_with("No changes needed. Configuration is up to date.") {
        let error = Error::Drift("Woodpecker", "woodpecker-settings");
        return Err(error);
    }
    let secrets = if setup.secrets.is_empty() {
        "none declared".to_owned()
    } else {
        format!("verified {}", setup.secrets.join(", "))
    };
    Ok(secrets)
}

pub fn finish(setup: &Prepared) -> Result<String, Error> {
    let root = destination(setup);
    process::run("woodpecker-settings", &["apply"], root)?;
    git::commit_all(root, "[feat] Project: Initialize from template")?;
    let temporary = tempfile::tempdir_in(root)?;
    let path = temporary.path().display();
    let tmpdir = format!("TMPDIR={path}");
    process::run("env", &[&tmpdir, "git", "push", "origin", "HEAD"], root)?;
    if let Err(error) = process::run("github-settings", &["push"], root) {
        let plan = process::run("github-settings", &["plan"], root)?;
        if plan != "GitHub settings are up to date" {
            let failure = Error::Process(error);
            return Err(failure);
        }
        let mut stderr = std::io::stderr();
        writeln!(
            stderr,
            "warning: {error}\nGitHub settings verified on recheck"
        )?;
    }
    let commit = git::head(root)?;
    Ok(commit)
}
