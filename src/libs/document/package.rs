use crate::libs::document::merge;

pub const FILE: &str = "package.json";
const VERSION_SECTIONS: [&str; 3] = ["dependencies", "devDependencies", "engines"];

type Value = serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Merge(#[from] merge::Error),
    #[error("template package.json is not an object")]
    NotObject,
}

fn preserve_section(synced: Value, project: Option<&Value>) -> Value {
    let Some(Value::Object(project)) = project else {
        return synced;
    };
    let Value::Object(synced) = synced else {
        return synced;
    };
    let versions = synced
        .into_iter()
        .map(|(name, value)| {
            let version = match (&value, project.get(&name)) {
                (Value::String(_), Some(local @ Value::String(_))) => local.clone(),
                _ => value,
            };
            (name, version)
        })
        .collect();
    Value::Object(versions)
}

fn preserve_versions(synced: Value, project: &Value) -> Value {
    let Value::Object(synced) = synced else {
        return synced;
    };
    let sections = synced
        .into_iter()
        .map(|(name, value)| {
            let key = name.as_str();
            let section = if VERSION_SECTIONS.contains(&key) {
                let local = project.get(key);
                preserve_section(value, local)
            } else {
                value
            };
            (name, section)
        })
        .collect();
    Value::Object(sections)
}

pub fn sync(template: &Value, base: Option<&Value>, project: &Value) -> Result<Value, Error> {
    let Some(object) = template.as_object() else {
        return Err(Error::NotObject);
    };
    let shared = [
        "scripts",
        "devDependencies",
        "private",
        "type",
        "engines",
        "dependencies",
    ];
    let keys = shared
        .into_iter()
        .filter(|key| object.contains_key(*key))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let synced = merge::keys(template, base, project, &keys)?;
    let preserved = preserve_versions(synced, project);
    Ok(preserved)
}

#[cfg(test)]
mod tests {
    use super::sync;

    #[test]
    fn preserves_versions_while_merging_shared_keys() {
        let base = serde_json::json!({
            "scripts": { "check": "old", "removed": "old" },
            "devDependencies": { "lint": "1", "removed": "1" },
            "dependencies": { "removed": "1" },
            "engines": { "removed": "1" }
        });
        let template = serde_json::json!({
            "name": "template", "version": "0.1.0",
            "scripts": { "check": "new" },
            "devDependencies": { "lint": "2", "added": "2" },
            "dependencies": { "shared": "2", "added": "2" },
            "private": true, "type": "module", "engines": { "node": "24", "npm": "11" }
        });
        let project = serde_json::json!({
            "name": "project", "version": "3.0.0",
            "scripts": { "check": "old", "removed": "old", "custom": "test" },
            "devDependencies": { "lint": "1", "removed": "1", "test": "3" },
            "dependencies": { "shared": "1", "custom": "3", "removed": "2" },
            "private": false, "type": "commonjs",
            "engines": { "node": "22", "bun": "1", "removed": "2" }
        });
        let previous = Some(&base);
        let actual = sync(&template, previous, &project).expect("sync");
        let expected = serde_json::json!({
            "name": "project", "version": "3.0.0",
            "scripts": { "check": "new", "custom": "test" },
            "devDependencies": { "lint": "1", "test": "3", "added": "2" },
            "dependencies": { "shared": "1", "custom": "3", "added": "2" },
            "private": true, "type": "module", "engines": { "node": "22", "bun": "1", "npm": "11" }
        });
        assert_eq!(actual, expected);
    }

    #[test]
    fn keeps_an_entire_section_dropped_by_the_template() {
        let base = serde_json::json!({"dependencies": {"lib": "1"}});
        let template = serde_json::json!({"private": true});
        let project = serde_json::json!({"dependencies": {"lib": "^2", "local": "3"}});
        let previous = Some(&base);
        let actual = sync(&template, previous, &project).expect("sync");
        let expected = serde_json::json!({
            "dependencies": {"lib": "^2", "local": "3"},
            "private": true
        });
        assert_eq!(actual, expected);
    }
}
