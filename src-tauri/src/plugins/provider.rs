use chrono::Utc;

use crate::db::Database;
use crate::plugins::redactor::merge_secret_updates;
use crate::plugins::registry::PluginRegistry;
use crate::plugins::runtime::{
    run_plugin_sync, run_plugin_test, PluginExecutionInput, PluginTestRunOutput, PluginWindow,
};
use crate::plugins::PluginSourceConfig;
use crate::sync::{SourceError, SyncEngine, SyncReport};

pub const PLUGIN_MISSING_PREFIX: &str = "PLUGIN_MISSING:";

pub fn format_plugin_missing_error(plugin_id: &str) -> String {
    format!("{PLUGIN_MISSING_PREFIX}{plugin_id}")
}

/// Executes a pull sync for a `source_type = 'plugin'` source and commits
/// both todos and `ctx.state` atomically on success.
pub async fn sync_plugin_source(
    db: &Database,
    registry: &PluginRegistry,
    source_id: &str,
) -> Result<SyncReport, SourceError> {
    let source = db.get_source(source_id)?;
    let cfg: PluginSourceConfig = serde_json::from_value(source.config_json.clone())
        .map_err(|e| SourceError::Parse(format!("invalid plugin source config: {e}")))?;

    let Some(plugin) = registry.get(&cfg.plugin_id) else {
        let err_msg = format_plugin_missing_error(&cfg.plugin_id);
        let _ = db.record_source_sync_status(source_id, false, Some(&err_msg));
        return Err(SourceError::Parse(err_msg));
    };

    let now = Utc::now().timestamp();
    let initial_state = db.get_plugin_source_state(source_id).unwrap_or_default();
    let locale = db
        .get_settings()
        .map(|s| s.window.locale)
        .unwrap_or_else(|_| "zh-CN".to_string());

    let input = PluginExecutionInput {
        plugin,
        plugin_config: cfg.plugin_config.clone(),
        initial_state,
        window: PluginWindow::from_now(now, cfg.window_past_days, cfg.window_future_days),
        locale,
        allow_insecure_tls: cfg.allow_insecure_tls,
    };

    match run_plugin_sync(input).await {
        Ok(run_out) => {
            if let Ok(logs_val) = serde_json::to_value(&run_out.logs) {
                let _ = db.save_plugin_sync_logs(source_id, &logs_val);
            }
            let report = match run_out.payload {
                Some(payload) => SyncEngine::apply_payload(
                    db,
                    source_id,
                    payload,
                    cfg.default_important,
                    cfg.default_urgent,
                )?,
                None => SyncReport {
                    source_id: source_id.to_string(),
                    created: 0,
                    updated: 0,
                    deleted: 0,
                    synced_at: now,
                },
            };
            let _ = db.save_plugin_source_state(source_id, &run_out.next_state);
            let _ = db.record_source_sync_status(source_id, true, None);
            Ok(report)
        }
        Err((err_msg, logs)) => {
            if let Ok(logs_val) = serde_json::to_value(&logs) {
                let _ = db.save_plugin_sync_logs(source_id, &logs_val);
            }
            let _ = db.record_source_sync_status(source_id, false, Some(&err_msg));
            Err(SourceError::Parse(err_msg))
        }
    }
}

/// Runs a dry-run test (`testConnection` or fallback `sync`) without mutating todos or state.
pub async fn test_plugin_source_config(
    db: &Database,
    registry: &PluginRegistry,
    plugin_id: &str,
    source_id: Option<&str>,
    plugin_config: serde_json::Value,
    window_past_days: i64,
    window_future_days: i64,
    allow_insecure_tls: bool,
) -> Result<PluginTestRunOutput, String> {
    let plugin = registry
        .get(plugin_id)
        .ok_or_else(|| format!("plugin '{plugin_id}' is not installed"))?;

    // If testing an existing source, merge unchanged secret masks from DB
    let effective_plugin_config = if let Some(sid) = source_id {
        if let Ok(existing_source) = db.get_source(sid) {
            let incoming_wrapper = serde_json::json!({ "plugin_config": plugin_config });
            let merged = merge_secret_updates(
                Some(&plugin.manifest),
                &existing_source.config_json,
                &incoming_wrapper,
            );
            merged
                .get("plugin_config")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({}))
        } else {
            plugin_config
        }
    } else {
        plugin_config
    };

    let initial_state = source_id
        .and_then(|sid| db.get_plugin_source_state(sid).ok())
        .unwrap_or_default();
    let locale = db
        .get_settings()
        .map(|s| s.window.locale)
        .unwrap_or_else(|_| "zh-CN".to_string());
    let now = Utc::now().timestamp();

    let output = run_plugin_test(PluginExecutionInput {
        plugin,
        plugin_config: effective_plugin_config,
        initial_state,
        window: PluginWindow::from_now(now, window_past_days, window_future_days),
        locale,
        allow_insecure_tls,
    })
    .await;

    if let Some(sid) = source_id {
        if let Ok(logs_val) = serde_json::to_value(&output.logs) {
            let _ = db.save_plugin_sync_logs(sid, &logs_val);
        }
    }

    Ok(output)
}
