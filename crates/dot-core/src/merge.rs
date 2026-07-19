//! Merging a repo JSON file into one the machine also writes to.

use serde_json::Value;

/// Repo values win, lists gain the repo's missing entries, everything else on the machine stays.
pub fn merge(machine: &mut Value, repo: &Value) {
    match (machine, repo) {
        (Value::Object(machine), Value::Object(repo)) => {
            for (key, value) in repo {
                match machine.get_mut(key) {
                    Some(current) => merge(current, value),
                    None => {
                        machine.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (Value::Array(machine), Value::Array(repo)) => {
            for value in repo {
                if !machine.contains(value) {
                    machine.push(value.clone());
                }
            }
        }
        (machine, repo) => *machine = repo.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_machine_keys_and_adds_repo_ones() {
        let mut machine = json!({
            "model": "opus",
            "permissions": { "defaultMode": "auto", "deny": ["a"] },
            "hooks": { "Stop": [1] }
        });
        let repo = json!({
            "permissions": { "defaultMode": "bypassPermissions", "deny": ["a", "b"] },
            "hooks": { "SessionStart": [2] }
        });
        merge(&mut machine, &repo);
        let expected = json!({
            "model": "opus",
            "permissions": { "defaultMode": "bypassPermissions", "deny": ["a", "b"] },
            "hooks": { "Stop": [1], "SessionStart": [2] }
        });
        assert_eq!(machine, expected);
        merge(&mut machine, &repo);
        assert_eq!(machine, expected, "merging twice changes nothing");
    }
}
