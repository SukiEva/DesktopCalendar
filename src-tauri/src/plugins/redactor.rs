use std::collections::HashSet;

use crate::plugins::manifest::{ConfigFieldType, PluginManifest};

pub const SECRET_MASK_SENTINEL: &str = "__SECRET_SET__";
pub const REDACTED_PLACEHOLDER: &str = "[REDACTED]";

#[derive(Debug, Clone, Default)]
pub struct SecretRedactor {
    secrets: Vec<String>,
}

impl SecretRedactor {
    pub fn from_config(
        manifest: Option<&PluginManifest>,
        plugin_config: &serde_json::Value,
    ) -> Self {
        let Some(manifest) = manifest else {
            return Self::default();
        };
        let Some(obj) = plugin_config.as_object() else {
            return Self::default();
        };
        let mut unique = HashSet::new();
        for field in &manifest.config_schema {
            if field.field_type != ConfigFieldType::Secret {
                continue;
            }
            if let Some(raw) = obj.get(&field.key).and_then(|v| v.as_str()) {
                let trimmed = raw.trim();
                if !trimmed.is_empty() && trimmed != SECRET_MASK_SENTINEL {
                    unique.insert(raw.to_string());
                    if trimmed != raw {
                        unique.insert(trimmed.to_string());
                    }
                    let encoded = simple_percent_encode(trimmed);
                    if encoded != trimmed {
                        unique.insert(encoded);
                    }
                }
            }
        }
        let mut secrets: Vec<String> = unique.into_iter().collect();
        // Longest first so substrings don't leave partial fragments behind
        secrets.sort_by(|a, b| b.len().cmp(&a.len()));
        Self { secrets }
    }

    pub fn redact(&self, input: &str) -> String {
        if self.secrets.is_empty() || input.is_empty() {
            return input.to_string();
        }
        let mut out = input.to_string();
        for s in &self.secrets {
            if out.contains(s) {
                out = out.replace(s, REDACTED_PLACEHOLDER);
            }
        }
        out
    }

    pub fn redact_json(&self, value: &serde_json::Value) -> serde_json::Value {
        if self.secrets.is_empty() {
            return value.clone();
        }
        match value {
            serde_json::Value::String(s) => serde_json::Value::String(self.redact(s)),
            serde_json::Value::Array(arr) => {
                serde_json::Value::Array(arr.iter().map(|v| self.redact_json(v)).collect())
            }
            serde_json::Value::Object(map) => {
                let next = map
                    .iter()
                    .map(|(k, v)| (k.clone(), self.redact_json(v)))
                    .collect();
                serde_json::Value::Object(next)
            }
            other => other.clone(),
        }
    }
}

fn simple_percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Replaces non-empty secret fields inside `config_json.plugin_config` with `SECRET_MASK_SENTINEL`
/// before returning a `SourceView` to the frontend.
pub fn mask_source_config(
    manifest: Option<&PluginManifest>,
    config_json: &serde_json::Value,
) -> serde_json::Value {
    let Some(manifest) = manifest else {
        return config_json.clone();
    };
    let secret_keys: HashSet<&str> = manifest
        .config_schema
        .iter()
        .filter(|f| f.field_type == ConfigFieldType::Secret)
        .map(|f| f.key.as_str())
        .collect();
    if secret_keys.is_empty() {
        return config_json.clone();
    }

    let mut cloned = config_json.clone();
    if let Some(plugin_cfg) = cloned
        .get_mut("plugin_config")
        .and_then(|v| v.as_object_mut())
    {
        for key in secret_keys {
            if let Some(val) = plugin_cfg.get_mut(key) {
                if let Some(s) = val.as_str() {
                    if !s.is_empty() {
                        *val = serde_json::Value::String(SECRET_MASK_SENTINEL.to_string());
                    }
                }
            }
        }
    }
    cloned
}

/// Merges incoming `config_json` with existing DB `config_json` so that masked or blank
/// secret inputs keep the stored secret value, while explicit `null` clears it.
pub fn merge_secret_updates(
    manifest: Option<&PluginManifest>,
    existing_config: &serde_json::Value,
    incoming_config: &serde_json::Value,
) -> serde_json::Value {
    let Some(manifest) = manifest else {
        return incoming_config.clone();
    };
    let secret_keys: HashSet<&str> = manifest
        .config_schema
        .iter()
        .filter(|f| f.field_type == ConfigFieldType::Secret)
        .map(|f| f.key.as_str())
        .collect();
    if secret_keys.is_empty() {
        return incoming_config.clone();
    }

    let existing_pc = existing_config
        .get("plugin_config")
        .and_then(|v| v.as_object());
    let mut merged = incoming_config.clone();
    if let Some(incoming_pc) = merged
        .get_mut("plugin_config")
        .and_then(|v| v.as_object_mut())
    {
        for key in secret_keys {
            let old_val = existing_pc.and_then(|m| m.get(key)).cloned();
            match incoming_pc.get(key) {
                Some(serde_json::Value::Null) => {
                    incoming_pc.insert(key.to_string(), serde_json::Value::String(String::new()));
                }
                Some(serde_json::Value::String(s))
                    if s.is_empty() || s == SECRET_MASK_SENTINEL =>
                {
                    if let Some(prev) = old_val {
                        incoming_pc.insert(key.to_string(), prev);
                    }
                }
                None => {
                    if let Some(prev) = old_val {
                        incoming_pc.insert(key.to_string(), prev);
                    }
                }
                _ => {}
            }
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::{ConfigFieldSchema, PluginDefaults, PluginPermissions};

    fn sample_manifest() -> PluginManifest {
        PluginManifest {
            api_version: 1,
            id: "demo".into(),
            name: "Demo".into(),
            name_en: "Demo".into(),
            version: "1.0.0".into(),
            description: "".into(),
            description_en: "".into(),
            author: "".into(),
            entry: "index.js".into(),
            permissions: PluginPermissions {
                network: vec!["*".into()],
            },
            defaults: PluginDefaults::default(),
            config_schema: vec![
                ConfigFieldSchema {
                    key: "baseUrl".into(),
                    field_type: ConfigFieldType::String,
                    label: "URL".into(),
                    label_en: "URL".into(),
                    placeholder: "".into(),
                    placeholder_en: "".into(),
                    description: "".into(),
                    description_en: "".into(),
                    required: true,
                    default: None,
                    options: vec![],
                },
                ConfigFieldSchema {
                    key: "token".into(),
                    field_type: ConfigFieldType::Secret,
                    label: "Token".into(),
                    label_en: "Token".into(),
                    placeholder: "".into(),
                    placeholder_en: "".into(),
                    description: "".into(),
                    description_en: "".into(),
                    required: true,
                    default: None,
                    options: vec![],
                },
            ],
        }
    }

    #[test]
    fn masks_merges_and_redacts_secrets() {
        let m = sample_manifest();
        let stored = serde_json::json!({
            "plugin_id": "demo",
            "plugin_config": { "baseUrl": "https://a.local", "token": "s3cr3t=val" }
        });

        let masked = mask_source_config(Some(&m), &stored);
        assert_eq!(masked["plugin_config"]["token"], SECRET_MASK_SENTINEL);
        assert_eq!(masked["plugin_config"]["baseUrl"], "https://a.local");

        // Keep existing secret when sentinel or empty string sent
        let update_keep = serde_json::json!({
            "plugin_id": "demo",
            "plugin_config": { "baseUrl": "https://b.local", "token": SECRET_MASK_SENTINEL }
        });
        let merged = merge_secret_updates(Some(&m), &stored, &update_keep);
        assert_eq!(merged["plugin_config"]["token"], "s3cr3t=val");
        assert_eq!(merged["plugin_config"]["baseUrl"], "https://b.local");

        // Clear secret when explicit null sent
        let update_clear = serde_json::json!({
            "plugin_id": "demo",
            "plugin_config": { "baseUrl": "https://b.local", "token": null }
        });
        let cleared = merge_secret_updates(Some(&m), &stored, &update_clear);
        assert_eq!(cleared["plugin_config"]["token"], "");

        // Redact raw & percent-encoded forms
        let redactor = SecretRedactor::from_config(Some(&m), &stored["plugin_config"]);
        assert_eq!(
            redactor.redact("Failed with cookie s3cr3t=val and s3cr3t%3Dval"),
            "Failed with cookie [REDACTED] and [REDACTED]"
        );
    }
}
