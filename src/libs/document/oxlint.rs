use serde_json::Value;

use crate::libs::document::merge;

pub const FILE: &str = ".oxlintrc.json";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Merge(#[from] merge::Error),
}

pub fn sync(template: &Value, base: Option<&Value>, project: &Value) -> Result<Value, Error> {
    let keys = ["$schema".to_owned(), "extends".to_owned()];
    let synced = merge::keys(template, base, project, &keys)?;
    Ok(synced)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_the_shared_config_without_removing_project_rules() {
        let template = serde_json::json!({
            "$schema": "./node_modules/oxlint/configuration_schema.json",
            "extends": ["./.oxlintrc.base.json"]
        });
        let project = serde_json::json!({
            "jsPlugins": ["./.oxlint/project/plugin.ts"],
            "overrides": [{"files": ["extensions/**/*.ts"], "rules": {"project/tool-card-boundary": "error"}}]
        });
        let expected = serde_json::json!({
            "$schema": "./node_modules/oxlint/configuration_schema.json",
            "extends": ["./.oxlintrc.base.json"],
            "jsPlugins": ["./.oxlint/project/plugin.ts"],
            "overrides": [{"files": ["extensions/**/*.ts"], "rules": {"project/tool-card-boundary": "error"}}]
        });

        let actual = sync(&template, None, &project).expect("reconcile config");
        assert_eq!(actual, expected);
        assert_eq!(
            sync(&template, Some(&template), &actual).expect("reconcile again"),
            expected
        );
    }
}
