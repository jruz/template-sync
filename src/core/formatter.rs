use std::path::Path;

use crate::utils::process;

const PROGRAM: &str = "nix";
const COMMAND: [&str; 4] = ["run", "nixpkgs#oxfmt", "--", "--write"];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Process(#[from] process::Error),
}

pub fn files(project: &Path, files: &[&str]) -> Result<(), Error> {
    let files = files.iter().copied();
    let arguments = COMMAND.into_iter().chain(files).collect::<Vec<_>>();
    process::run(PROGRAM, &arguments, project)?;
    Ok(())
}

pub fn repository(project: &Path) -> Result<(), Error> {
    files(project, &["."])
}
