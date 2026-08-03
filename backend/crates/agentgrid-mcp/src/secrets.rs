use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::McpDispatchError;

/// Validates and normalizes MCP environment-variable references.
///
/// Secret references contain variable names only. Their values are resolved
/// from the AgentGrid process environment immediately before an MCP child
/// process is started.
pub fn validate_secret_refs(secret_refs: &Value) -> Result<Vec<String>, McpDispatchError> {
    let references = secret_refs.as_array().ok_or_else(|| {
        McpDispatchError::InvalidConfiguration("secret_refs must be a JSON array".to_owned())
    })?;

    let mut names = BTreeSet::new();

    for reference in references {
        let name = reference.as_str().ok_or_else(|| {
            McpDispatchError::InvalidConfiguration("secret_refs entries must be strings".to_owned())
        })?;

        let trimmed = name.trim();

        if trimmed.is_empty() {
            return Err(McpDispatchError::InvalidConfiguration(
                "secret reference names must not be empty".to_owned(),
            ));
        }

        if trimmed != name {
            return Err(McpDispatchError::InvalidConfiguration(
                "secret reference names must not contain surrounding whitespace".to_owned(),
            ));
        }

        if !is_portable_environment_name(name) {
            return Err(McpDispatchError::InvalidConfiguration(
                "secret reference names must use portable environment-variable syntax".to_owned(),
            ));
        }

        if !names.insert(name.to_owned()) {
            return Err(McpDispatchError::InvalidConfiguration(format!(
                "duplicate secret reference {name}"
            )));
        }
    }

    Ok(names.into_iter().collect())
}

/// Resolves secret values without exposing them through persisted configuration.
pub(crate) fn resolve_secret_environment(
    secret_refs: &Value,
    configured_environment: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, McpDispatchError> {
    resolve_secret_environment_with(secret_refs, configured_environment, |name| {
        std::env::var(name).ok()
    })
}

fn resolve_secret_environment_with<F>(
    secret_refs: &Value,
    configured_environment: &BTreeMap<String, String>,
    mut lookup: F,
) -> Result<BTreeMap<String, String>, McpDispatchError>
where
    F: FnMut(&str) -> Option<String>,
{
    let names = validate_secret_refs(secret_refs)?;
    let mut resolved = BTreeMap::new();

    for name in names {
        if configured_environment.contains_key(&name) {
            return Err(McpDispatchError::InvalidConfiguration(format!(
                "secret reference {name} conflicts with configuration.env"
            )));
        }

        let value =
            lookup(&name).ok_or_else(|| McpDispatchError::SecretUnavailable(name.clone()))?;

        resolved.insert(name, value);
    }

    Ok(resolved)
}

fn is_portable_environment_name(name: &str) -> bool {
    let mut characters = name.chars();

    let Some(first) = characters.next() else {
        return false;
    };

    if first != '_' && !first.is_ascii_alphabetic() {
        return false;
    }

    characters.all(|character| character == '_' || character.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use super::{resolve_secret_environment_with, validate_secret_refs};
    use crate::McpDispatchError;

    #[test]
    fn secret_references_accept_portable_unique_names() -> Result<(), McpDispatchError> {
        let references = validate_secret_refs(&json!(["MCP_TOKEN", "AGENTGRID_API_KEY"]))?;

        assert_eq!(
            references,
            vec!["AGENTGRID_API_KEY".to_owned(), "MCP_TOKEN".to_owned()]
        );

        Ok(())
    }

    #[test]
    fn secret_references_reject_non_string_entries() {
        let result = validate_secret_refs(&json!(["MCP_TOKEN", 42]));

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn secret_references_reject_invalid_names() {
        for references in [
            json!([""]),
            json!([" MCP_TOKEN"]),
            json!(["MCP-TOKEN"]),
            json!(["9MCP_TOKEN"]),
        ] {
            assert!(matches!(
                validate_secret_refs(&references),
                Err(McpDispatchError::InvalidConfiguration(_))
            ));
        }
    }

    #[test]
    fn secret_references_reject_duplicates() {
        let result = validate_secret_refs(&json!(["MCP_TOKEN", "MCP_TOKEN"]));

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }

    #[test]
    fn secret_environment_resolves_values_without_persisting_them() -> Result<(), McpDispatchError>
    {
        let resolved =
            resolve_secret_environment_with(&json!(["MCP_TOKEN"]), &BTreeMap::new(), |name| {
                if name == "MCP_TOKEN" {
                    Some("agentgrid-test-secret".to_owned())
                } else {
                    None
                }
            })?;

        assert_eq!(
            resolved.get("MCP_TOKEN").map(String::as_str),
            Some("agentgrid-test-secret")
        );

        Ok(())
    }

    #[test]
    fn missing_secret_reports_only_its_name() -> Result<(), McpDispatchError> {
        let error = match resolve_secret_environment_with(
            &json!(["MCP_TOKEN"]),
            &BTreeMap::new(),
            |_| None,
        ) {
            Err(error) => error,
            Ok(_) => {
                return Err(McpDispatchError::InvalidConfiguration(
                    "missing secret unexpectedly resolved".to_owned(),
                ));
            }
        };

        assert!(matches!(
            error,
            McpDispatchError::SecretUnavailable(name)
                if name == "MCP_TOKEN"
        ));

        Ok(())
    }

    #[test]
    fn secret_reference_cannot_override_literal_environment() {
        let configured_environment =
            BTreeMap::from([("MCP_TOKEN".to_owned(), "ordinary-value".to_owned())]);

        let result =
            resolve_secret_environment_with(&json!(["MCP_TOKEN"]), &configured_environment, |_| {
                Some("secret-value".to_owned())
            });

        assert!(matches!(
            result,
            Err(McpDispatchError::InvalidConfiguration(_))
        ));
    }
}
