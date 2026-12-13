pub mod http_bridge;
pub mod installer;
pub mod manifest;
pub mod provider;
pub mod redactor;
pub mod registry;
pub mod runtime;

use serde::{Deserialize, Serialize};

use crate::plugins::manifest::PluginManifest;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLogEntry {
    pub timestamp: i64,
    pub level: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginSummary {
    pub manifest: PluginManifest,
    pub source_count: usize,
    pub wildcard_network: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginListResponse {
    pub plugins: Vec<PluginSummary>,
    pub errors: Vec<registry::PluginLoadError>,
    pub plugins_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSourceConfig {
    pub plugin_id: String,
    #[serde(default)]
    pub plugin_config: serde_json::Value,
    #[serde(default = "default_poll_interval")]
    pub poll_interval_minutes: u32,
    #[serde(default = "default_past_days")]
    pub window_past_days: i64,
    #[serde(default = "default_future_days")]
    pub window_future_days: i64,
    #[serde(default)]
    pub allow_insecure_tls: bool,
    #[serde(default)]
    pub default_important: bool,
    #[serde(default)]
    pub default_urgent: bool,
    #[serde(default = "default_true")]
    pub show_in_todos: bool,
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
