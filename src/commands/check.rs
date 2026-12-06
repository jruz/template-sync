use crate::core::manifest;
use crate::core::report;
use crate::core::snapshot;
use crate::core::source;
use crate::utils::output::Output;
use crate::utils::style::Style;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Manifest(#[from] manifest::Error),
    #[error(transparent)]
    Snapshot(#[from] snapshot::Error),
    #[error(transparent)]
    Source(#[from] source::Error),
}

pub fn run(review: bool, style: Style) -> Result<Output, Error> {
    let project = std::env::current_dir()?;
    let config = manifest::project(&project)?;
    let template = source::clone(&config.template)?;
    let template_root = template.path();
    if review {
        let findings = snapshot::review_findings(&project, template_root, &config)?;
        let text = match report::reviews(&findings, style) {
            Some(rendered) => rendered,
            None => "no review differences\n".to_owned(),
        };
        return Ok(Output {
            success: true,
            text,
        });
    }
    let base = source::clone_at(&config.template, &config.revision)?;
    let roots = snapshot::Roots {
        base: base.path(),
        project: &project,
        template: template_root,
    };
    let findings = snapshot::findings(&roots, &config)?;
    Ok(Output {
        success: !report::failed(&findings),
        text: report::files(&findings, style),
    })
}
