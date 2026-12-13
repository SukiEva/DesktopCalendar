use std::collections::HashSet;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use url::Url;

pub const SUPPORTED_API_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginManifest {
    pub api_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub name_en: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_entry")]
    pub entry: String,
    #[serde(default)]
    pub permissions: PluginPermissions,
    #[serde(default)]
    pub defaults: PluginDefaults,
    #[serde(default)]
    pub config_schema: Vec<ConfigFieldSchema>,
}

fn default_entry() -> String {
    "index.js".to_string()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginPermissions {
    #[serde(default)]
    pub network: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginDefaults {
    #[serde(default = "default_poll_interval")]
    pub poll_interval_minutes: u32,
    #[serde(default = "default_past_days")]
    pub window_past_days: i64,
    #[serde(default = "default_future_days")]
    pub window_future_days: i64,
    #[serde(default = "default_true")]
    pub show_in_todos: bool,
}

impl Default for PluginDefaults {
    fn default() -> Self {
        Self {
            poll_interval_minutes: default_poll_interval(),
            window_past_days: default_past_days(),
            window_future_days: default_future_days(),
            show_in_todos: true,
        }
    }
}

fn default_poll_interval() -> u32 {
    15
}
fn default_past_days() -> i64 {
    7
}
fn default_future_days() -> i64 {
    30
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFieldType {
    String,
    Secret,
    Number,
    Boolean,
    Select,
    Textarea,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFieldOption {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub label_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFieldSchema {
    pub key: String,
    #[serde(rename = "type")]
    pub field_type: ConfigFieldType,
    pub label: String,
    #[serde(default)]
    pub label_en: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub placeholder_en: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default: Option<serde_json::Value>,
    #[serde(default)]
    pub options: Vec<ConfigFieldOption>,
}

pub fn is_valid_plugin_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.len() < 2 || bytes.len() > 64 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes
        .iter()
        .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn is_safe_relative_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('\\') {
        return false;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return false;
    }
    let mut has_normal = false;
    for comp in path.components() {
        match comp {
            Component::Normal(_) => has_normal = true,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    has_normal
}

pub fn validate_network_pattern(pattern: &str) -> Result<(), String> {
    let trimmed = pattern.trim();
    if trimmed == "*" {
        return Ok(());
    }
    let (scheme, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| format!("network pattern '{trimmed}' must start with http:// or https:// or be '*'"))?;
    if scheme != "http" && scheme != "https" {
        return Err(format!(
            "network pattern '{trimmed}' has unsupported scheme '{scheme}'"
        ));
    }
    if rest.is_empty() {
        return Err(format!("network pattern '{trimmed}' is missing a host"));
    }
    let (host_port, _path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/*"),
    };
    if host_port.is_empty() {
        return Err(format!("network pattern '{trimmed}' is missing a host"));
    }
    Ok(())
}

/// Checks if a target URL is permitted by at least one `permissions.network` pattern.
pub fn url_matches_network_permissions(target_url: &str, patterns: &[String]) -> bool {
    let Ok(parsed) = Url::parse(target_url) else {
        return false;
    };
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return false;
    }
    let Some(target_host) = parsed.host_str() else {
        return false;
    };
    let target_host_lc = target_host.to_ascii_lowercase();
    let target_port = parsed.port_or_known_default();
    let target_path = parsed.path();

    for raw_pattern in patterns {
        let pattern = raw_pattern.trim();
        if pattern == "*" {
            return true;
        }
        let Some((pat_scheme, rest)) = pattern.split_once("://") else {
            continue;
        };
        if !pat_scheme.eq_ignore_ascii_case(scheme) {
            continue;
        }
        let (pat_host_port, pat_path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/*"),
        };

        // Split host & optional port (handles IPv6 [::1]:8080 as well)
        let (pat_host, pat_port) = split_host_port(pat_host_port);
        let pat_host_lc = pat_host.to_ascii_lowercase();

        // Check host match (exact or *.domain)
        let host_ok = if let Some(suffix) = pat_host_lc.strip_prefix("*.") {
            target_host_lc == suffix || target_host_lc.ends_with(&format!(".{suffix}"))
        } else {
            target_host_lc == pat_host_lc
        };
        if !host_ok {
            continue;
        }

        // Check port match (if pattern specifies an explicit port, or default port)
        let expected_port = pat_port.or_else(|| match pat_scheme.to_ascii_lowercase().as_str() {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        });
        if pat_port.is_some() && target_port != expected_port {
            continue;
        }
        // If pattern had no explicit port, still match standard port or any port?
        // Standard web extension convention: no port in pattern means default port, unless `:*`.
        if pat_port.is_none() && target_port != expected_port {
            continue;
        }

        // Check path match (trailing `*` prefix match or exact match)
        let path_ok = if let Some(prefix) = pat_path.strip_suffix('*') {
            target_path.starts_with(prefix)
        } else {
            target_path == pat_path
        };
        if path_ok {
            return true;
        }
    }

    false
}

fn split_host_port(host_port: &str) -> (&str, Option<u16>) {
    if host_port.starts_with('[') {
        if let Some(end_bracket) = host_port.find(']') {
            let host = &host_port[..=end_bracket];
            let remainder = &host_port[end_bracket + 1..];
            if let Some(port_str) = remainder.strip_prefix(':') {
                if let Ok(p) = port_str.parse::<u16>() {
                    return (host, Some(p));
                }
            }
            return (host, None);
        }
    }
    if let Some((host, port_str)) = host_port.rsplit_once(':') {
        if let Ok(p) = port_str.parse::<u16>() {
            return (host, Some(p));
        }
    }
    (host_port, None)
}

pub fn validate_manifest(
    manifest: &PluginManifest,
    plugin_dir: Option<&Path>,
) -> Result<(), String> {
    if manifest.api_version != SUPPORTED_API_VERSION {
        return Err(format!(
            "unsupported apiVersion {} (expected {})",
            manifest.api_version, SUPPORTED_API_VERSION
        ));
    }
    if !is_valid_plugin_id(&manifest.id) {
        return Err(format!(
            "invalid plugin id '{}': must be 2..64 lowercase alphanumeric, '-' or '_'",
            manifest.id
        ));
    }
    if manifest.name.trim().is_empty() {
        return Err("plugin manifest 'name' cannot be empty".into());
    }
    if manifest.version.trim().is_empty() {
        return Err("plugin manifest 'version' cannot be empty".into());
    }
    if !is_safe_relative_path(&manifest.entry)
        || !(manifest.entry.ends_with(".js") || manifest.entry.ends_with(".mjs"))
    {
        return Err(format!(
            "invalid entry '{}': must be a relative .js or .mjs file inside the plugin directory",
            manifest.entry
        ));
    }
    if let Some(dir) = plugin_dir {
        let entry_path = dir.join(&manifest.entry);
        if !entry_path.is_file() {
            return Err(format!("plugin entry file '{}' not found", manifest.entry));
        }
    }
    if manifest.permissions.network.is_empty() {
        return Err("permissions.network must declare at least one allowed pattern (or '*')".into());
    }
    for pat in &manifest.permissions.network {
        validate_network_pattern(pat)?;
    }
    let mut keys = HashSet::new();
    for field in &manifest.config_schema {
        if field.key.trim().is_empty() {
            return Err("configSchema field key cannot be empty".into());
        }
        if !keys.insert(field.key.clone()) {
            return Err(format!("duplicate configSchema key '{}'", field.key));
        }
        if field.label.trim().is_empty() {
            return Err(format!(
                "configSchema field '{}' label cannot be empty",
                field.key
            ));
        }
        if field.field_type == ConfigFieldType::Select && field.options.is_empty() {
            return Err(format!(
                "configSchema select field '{}' must define at least one option",
                field.key
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_network_permissions_matching() {
        let patterns = vec![
            "https://meeting.corp.internal/*".to_string(),
            "https://*.example.com/api/*".to_string(),
            "http://10.0.0.5:8080/*".to_string(),
        ];

        assert!(url_matches_network_permissions(
            "https://meeting.corp.internal/api/v1/list",
            &patterns
        ));
        assert!(!url_matches_network_permissions(
            "http://meeting.corp.internal/api/v1/list",
            &patterns
        ));
        assert!(url_matches_network_permissions(
            "https://sub.example.com/api/meetings",
            &patterns
        ));
        assert!(!url_matches_network_permissions(
            "https://sub.example.com/other",
            &patterns
        ));
        assert!(url_matches_network_permissions(
            "http://10.0.0.5:8080/events",
            &patterns
        ));
        assert!(!url_matches_network_permissions(
            "http://10.0.0.5:9090/events",
            &patterns
        ));
        assert!(!url_matches_network_permissions(
            "file:///etc/passwd",
            &["*".to_string()]
        ));
        assert!(url_matches_network_permissions(
            "https://anything.local/test",
            &["*".to_string()]
        ));
    }

    #[test]
    fn validates_plugin_id_and_relative_paths() {
        assert!(is_valid_plugin_id("corp-meeting_1"));
        assert!(!is_valid_plugin_id("A"));
        assert!(!is_valid_plugin_id("../evil"));
        assert!(!is_valid_plugin_id("CorpMeeting"));

        assert!(is_safe_relative_path("index.js"));
        assert!(is_safe_relative_path("src/helper.js"));
        assert!(!is_safe_relative_path("../escape.js"));
        assert!(!is_safe_relative_path("/etc/passwd"));
    }
}
