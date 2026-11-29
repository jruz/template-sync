use std::path::{Path, PathBuf};

use super::apply;
use crate::core::compare;
use crate::core::formatter;
use crate::core::manifest;
use crate::core::source;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Apply(#[from] apply::Error),
    #[error(transparent)]
    Formatter(#[from] formatter::Error),
    #[error(transparent)]
    Manifest(#[from] manifest::Error),
    #[error("cannot read {0}")]
    ReadManifest(PathBuf, #[source] std::io::Error),
    #[error("cannot restore {0} after formatting failed: {1}")]
    RestoreManifest(PathBuf, formatter::Error, #[source] std::io::Error),
    #[error(transparent)]
    Source(#[from] source::Error),
}

fn record_and_format(
    project: &Path,
    config: manifest::Project,
    revision: &str,
) -> Result<(), Error> {
    let path = project.join(manifest::PROJECT_FILE);
    let previous = match std::fs::read(&path) {
        Ok(contents) => contents,
        Err(source) => {
            let error = Error::ReadManifest(path, source);
            return Err(error);
        }
    };
    manifest::record(project, config, revision)?;
    if let Err(formatting) = formatter::repository(project) {
        return match std::fs::write(&path, previous) {
            Ok(()) => {
                let error = Error::Formatter(formatting);
                Err(error)
            }
            Err(source) => {
                let error = Error::RestoreManifest(path, formatting, source);
                Err(error)
            }
        };
    }
    Ok(())
}

pub fn apply(
    project: &Path,
    template: &tempfile::TempDir,
    config: manifest::Project,
    findings: &[compare::Finding],
) -> Result<String, Error> {
    let template_root = template.path();
    apply::write(project, template_root, findings)?;
    let revision = source::head(template)?;
    record_and_format(project, config, &revision)?;
    Ok(revision)
}
