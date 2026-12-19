use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use chrono::Utc;
use rquickjs::function::Async;
use rquickjs::loader::{Loader, Resolver};
use rquickjs::{AsyncContext, AsyncRuntime, CatchResultExt, Ctx, Function, Module};
use serde::{Deserialize, Serialize};

use crate::plugins::http_bridge::{build_plugin_http_client, execute_http_request, HttpBridgeRequest};
use crate::plugins::redactor::SecretRedactor;
use crate::plugins::registry::InstalledPlugin;
use crate::plugins::PluginLogEntry;
use crate::sync::http_pull::ExternalTodoWire;
use crate::sync::{ExternalTodo, SyncPayload};

pub const PLUGIN_MEMORY_LIMIT_BYTES: usize = 32 * 1024 * 1024; // 32 MB
pub const PLUGIN_STACK_LIMIT_BYTES: usize = 2 * 1024 * 1024; // 2 MB
pub const PLUGIN_EXEC_TIMEOUT_SECS: u64 = 30;
pub const PLUGIN_MAX_LOGS: usize = 200;
pub const PLUGIN_MAX_STATE_BYTES: usize = 64 * 1024; // 64 KB

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginWindow {
    pub now: i64,
    pub past_days: i64,
    pub future_days: i64,
    pub start_at: i64,
    pub end_at: i64,
}

impl PluginWindow {
    pub fn from_now(now: i64, past_days: i64, future_days: i64) -> Self {
        let past = past_days.max(0);
        let future = future_days.max(0);
        Self {
            now,
            past_days: past,
            future_days: future,
            start_at: now - past * 86_400,
            end_at: now + future * 86_400,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PluginExecutionInput {
    pub plugin: InstalledPlugin,
    pub plugin_config: serde_json::Value,
    pub initial_state: serde_json::Map<String, serde_json::Value>,
    pub window: PluginWindow,
    pub locale: String,
    pub allow_insecure_tls: bool,
    pub proxy: crate::domain::ProxySettings,
}

#[derive(Debug)]
pub struct PluginSyncRunOutput {
    pub payload: Option<SyncPayload>,
    pub mode: String,
    pub items_count: usize,
    pub next_state: serde_json::Map<String, serde_json::Value>,
    pub logs: Vec<PluginLogEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginTestRunOutput {
    pub ok: bool,
    pub message: String,
    pub used_dry_run_sync: bool,
    pub mode: Option<String>,
    pub total_items: usize,
    pub preview_items: Vec<ExternalTodo>,
    pub logs: Vec<PluginLogEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSyncEnvelope {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    not_modified: bool,
    #[serde(default)]
    items: Vec<ExternalTodoWire>,
    #[serde(default)]
    next_state: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTestEnvelope {
    used_dry_run_sync: bool,
    ok: bool,
    #[serde(default)]
    message: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    items: Vec<ExternalTodoWire>,
}

/// Module resolver & loader strictly jailed to the plugin's root directory.
struct PluginDirModuleLoader {
    root: PathBuf,
}

impl PluginDirModuleLoader {
    fn new(root: PathBuf) -> Self {
        let canonical = fs::canonicalize(&root).unwrap_or(root);
        Self { root: canonical }
    }

    fn resolve_within_root(&self, base: &str, name: &str) -> Result<PathBuf, String> {
        if !name.starts_with("./") && !name.starts_with("../") {
            return Err(format!(
                "bare module specifier '{name}' is not allowed; use relative paths inside the plugin directory"
            ));
        }

        let base_dir = if base == "__runner__.mjs" || base.is_empty() {
            self.root.clone()
        } else {
            Path::new(base)
                .parent()
                .map(|p| self.root.join(p))
                .unwrap_or_else(|| self.root.clone())
        };

        let joined = base_dir.join(name);
        let normalized = normalize_path(&joined);
        let canonical = fs::canonicalize(&normalized)
            .map_err(|_| format!("plugin module not found: '{name}'"))?;

        if !canonical.starts_with(&self.root) {
            return Err(format!(
                "module path '{name}' escapes plugin directory"
            ));
        }
        if !canonical.is_file() {
            return Err(format!("module path '{name}' is not a file"));
        }
        Ok(canonical)
    }
}

fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl Resolver for PluginDirModuleLoader {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
    ) -> rquickjs::Result<String> {
        let resolved = self
            .resolve_within_root(base, name)
            .map_err(|msg| rquickjs::Error::new_resolving_message(base, name, msg))?;
        let rel = resolved
            .strip_prefix(&self.root)
            .map_err(|_| rquickjs::Error::new_resolving_message(base, name, "path outside root"))?;
        Ok(rel.to_string_lossy().replace('\\', "/"))
    }
}

impl Loader for PluginDirModuleLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
    ) -> rquickjs::Result<Module<'js, rquickjs::module::Declared>> {
        let full_path = self.root.join(name);
        let canonical = fs::canonicalize(&full_path)
            .map_err(|_| rquickjs::Error::new_loading_message(name, "file not found"))?;
        if !canonical.starts_with(&self.root) {
            return Err(rquickjs::Error::new_loading_message(
                name,
                "path escapes plugin directory",
            ));
        }
        let source = fs::read_to_string(&canonical)
            .map_err(|e| rquickjs::Error::new_loading_message(name, e.to_string()))?;
        Module::declare(ctx.clone(), name, source)
    }
}

/// Executes a plugin's `sync(ctx)` in a fresh QuickJS sandbox.
pub async fn run_plugin_sync(
    input: PluginExecutionInput,
) -> Result<PluginSyncRunOutput, (String, Vec<PluginLogEntry>)> {
    let redactor = Arc::new(SecretRedactor::from_config(
        Some(&input.plugin.manifest),
        &input.plugin_config,
    ));
    let logs: Arc<Mutex<Vec<PluginLogEntry>>> = Arc::new(Mutex::new(Vec::new()));

    let res = tokio::time::timeout(
        Duration::from_secs(PLUGIN_EXEC_TIMEOUT_SECS),
        run_js_on_isolated_thread(input.clone(), "sync", Arc::clone(&redactor), Arc::clone(&logs)),
    )
    .await;

    let collected_logs = logs.lock().map(|g| g.clone()).unwrap_or_default();
    let json_output = match res {
        Ok(Ok(out)) => out,
        Ok(Err(err)) => return Err((redactor.redact(&err), collected_logs)),
        Err(_) => {
            return Err((
                format!(
                    "plugin execution timed out after {}s",
                    PLUGIN_EXEC_TIMEOUT_SECS
                ),
                collected_logs,
            ))
        }
    };

    let envelope: RawSyncEnvelope = serde_json::from_str(&json_output).map_err(|e| {
        (
            redactor.redact(&format!("invalid sync() return value: {e}")),
            collected_logs.clone(),
        )
    })?;

    // Enforce 64 KB state limit before returning
    let state_bytes = serde_json::to_string(&serde_json::Value::Object(envelope.next_state.clone()))
        .map(|s| s.len())
        .unwrap_or(usize::MAX);
    if state_bytes > PLUGIN_MAX_STATE_BYTES {
        return Err((
            format!("plugin state exceeds {} KB limit", PLUGIN_MAX_STATE_BYTES / 1024),
            collected_logs,
        ));
    }

    if envelope.not_modified {
        return Ok(PluginSyncRunOutput {
            payload: None,
            mode: envelope.mode.unwrap_or_else(|| "full".into()),
            items_count: 0,
            next_state: envelope.next_state,
            logs: collected_logs,
        });
    }

    let mut todos = Vec::with_capacity(envelope.items.len());
    for (idx, wire) in envelope.items.into_iter().enumerate() {
        let todo = wire.into_external_todo().map_err(|e| {
            (
                redactor.redact(&format!("item[{idx}] validation failed: {e}")),
                collected_logs.clone(),
            )
        })?;
        todos.push(todo);
    }

    let mode = envelope
        .mode
        .as_deref()
        .unwrap_or("full")
        .trim()
        .to_ascii_lowercase();
    let items_count = todos.len();
    let payload = match mode.as_str() {
        "full" | "" => SyncPayload::FullSnapshot(todos),
        "upsert" => SyncPayload::UpsertOnly(todos),
        other => {
            return Err((
                format!("unsupported sync mode '{other}' (expected 'full' or 'upsert')"),
                collected_logs,
            ))
        }
    };

    Ok(PluginSyncRunOutput {
        payload: Some(payload),
        mode: if mode.is_empty() { "full".into() } else { mode },
        items_count,
        next_state: envelope.next_state,
        logs: collected_logs,
    })
}

/// Executes a plugin's `testConnection(ctx)` (or falls back to dry-run `sync(ctx)`).
pub async fn run_plugin_test(input: PluginExecutionInput) -> PluginTestRunOutput {
    let redactor = Arc::new(SecretRedactor::from_config(
        Some(&input.plugin.manifest),
        &input.plugin_config,
    ));
    let logs: Arc<Mutex<Vec<PluginLogEntry>>> = Arc::new(Mutex::new(Vec::new()));

    let res = tokio::time::timeout(
        Duration::from_secs(PLUGIN_EXEC_TIMEOUT_SECS),
        run_js_on_isolated_thread(input.clone(), "test", Arc::clone(&redactor), Arc::clone(&logs)),
    )
    .await;

    let collected_logs = logs.lock().map(|g| g.clone()).unwrap_or_default();
    let json_output = match res {
        Ok(Ok(out)) => out,
        Ok(Err(err)) => {
            return PluginTestRunOutput {
                ok: false,
                message: redactor.redact(&err),
                used_dry_run_sync: false,
                mode: None,
                total_items: 0,
                preview_items: vec![],
                logs: collected_logs,
            };
        }
        Err(_) => {
            return PluginTestRunOutput {
                ok: false,
                message: format!(
                    "plugin execution timed out after {}s",
                    PLUGIN_EXEC_TIMEOUT_SECS
                ),
                used_dry_run_sync: false,
                mode: None,
                total_items: 0,
                preview_items: vec![],
                logs: collected_logs,
            };
        }
    };

    let envelope: RawTestEnvelope = match serde_json::from_str(&json_output) {
        Ok(e) => e,
        Err(e) => {
            return PluginTestRunOutput {
                ok: false,
                message: redactor.redact(&format!("invalid plugin test return value: {e}")),
                used_dry_run_sync: false,
                mode: None,
                total_items: 0,
                preview_items: vec![],
                logs: collected_logs,
            };
        }
    };

    if !envelope.used_dry_run_sync {
        return PluginTestRunOutput {
            ok: envelope.ok,
            message: redactor.redact(&envelope.message),
            used_dry_run_sync: false,
            mode: None,
            total_items: 0,
            preview_items: vec![],
            logs: collected_logs,
        };
    }

    let mut valid_items = Vec::with_capacity(envelope.items.len());
    for (idx, wire) in envelope.items.into_iter().enumerate() {
        match wire.into_external_todo() {
            Ok(todo) => valid_items.push(todo),
            Err(e) => {
                return PluginTestRunOutput {
                    ok: false,
                    message: redactor.redact(&format!("item[{idx}] validation failed: {e}")),
                    used_dry_run_sync: true,
                    mode: envelope.mode,
                    total_items: valid_items.len(),
                    preview_items: valid_items.into_iter().take(5).collect(),
                    logs: collected_logs,
                };
            }
        }
    }

    let total = valid_items.len();
    let preview: Vec<ExternalTodo> = valid_items.into_iter().take(5).collect();
    PluginTestRunOutput {
        ok: true,
        message: if envelope.message.is_empty() {
            format!("OK ({total} items)")
        } else {
            redactor.redact(&envelope.message)
        },
        used_dry_run_sync: true,
        mode: Some(envelope.mode.unwrap_or_else(|| "full".into())),
        total_items: total,
        preview_items: preview,
        logs: collected_logs,
    }
}

async fn run_js_on_isolated_thread(
    input: PluginExecutionInput,
    operation: &'static str,
    redactor: Arc<SecretRedactor>,
    logs: Arc<Mutex<Vec<PluginLogEntry>>>,
) -> Result<String, String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name(format!("plugin-js-{}", input.plugin.manifest.id))
        .spawn(move || {
            let outcome = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(local_rt) => local_rt.block_on(execute_js_operation(
                    &input,
                    operation,
                    redactor,
                    logs,
                )),
                Err(e) => Err(format!("failed to create plugin async runtime: {e}")),
            };
            let _ = tx.send(outcome);
        })
        .map_err(|e| format!("failed to spawn plugin worker thread: {e}"))?;

    rx.await
        .map_err(|_| "plugin worker thread terminated unexpectedly".to_string())?
}

async fn execute_js_operation(
    input: &PluginExecutionInput,
    operation: &str,
    redactor: Arc<SecretRedactor>,
    logs: Arc<Mutex<Vec<PluginLogEntry>>>,
) -> Result<String, String> {
    let http_client = Arc::new(build_plugin_http_client(
        input.allow_insecure_tls,
        &input.proxy,
    )?);
    let allowed_patterns = Arc::new(input.plugin.manifest.permissions.network.clone());

    let rt = AsyncRuntime::new().map_err(|e| format!("failed to init JS runtime: {e}"))?;
    rt.set_memory_limit(PLUGIN_MEMORY_LIMIT_BYTES).await;
    rt.set_max_stack_size(PLUGIN_STACK_LIMIT_BYTES).await;

    let deadline = Instant::now() + Duration::from_secs(PLUGIN_EXEC_TIMEOUT_SECS);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)))
        .await;

    let resolver = PluginDirModuleLoader::new(input.plugin.dir.clone());
    let loader = PluginDirModuleLoader::new(input.plugin.dir.clone());
    rt.set_loader(resolver, loader).await;

    let ctx = AsyncContext::full(&rt)
        .await
        .map_err(|e| format!("failed to init JS context: {e}"))?;

    let entry_specifier = format!("./{}", input.plugin.manifest.entry.trim_start_matches("./"));
    let bootstrap_payload = serde_json::json!({
        "config": input.plugin_config,
        "state": input.initial_state,
        "window": input.window,
        "locale": input.locale,
        "operation": operation,
    });
    let bootstrap_json = serde_json::to_string(&bootstrap_payload)
        .map_err(|e| format!("failed to serialize plugin context: {e}"))?;

    let result_slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
    let result_slot_ok = Arc::clone(&result_slot);
    let result_slot_err = Arc::clone(&result_slot);

    let redactor_log = Arc::clone(&redactor);
    let logs_handle = Arc::clone(&logs);

    let runner_source = build_runner_module(&entry_specifier);

    ctx.with(move |js_ctx| -> Result<(), String> {
        let globals = js_ctx.globals();

        globals
            .set("__PLUGIN_BOOTSTRAP_JSON__", bootstrap_json)
            .map_err(|e| format!("failed to inject bootstrap json: {e}"))?;

        let log_fn = Function::new(
            js_ctx.clone(),
            move |level: String, message: String, data_json: String| {
                let mut guard = match logs_handle.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                if guard.len() >= PLUGIN_MAX_LOGS {
                    return;
                }
                let redacted_msg = redactor_log.redact(&message);
                let redacted_data = if data_json.is_empty() {
                    None
                } else {
                    serde_json::from_str::<serde_json::Value>(&data_json)
                        .ok()
                        .map(|v| redactor_log.redact_json(&v))
                };
                guard.push(PluginLogEntry {
                    timestamp: Utc::now().timestamp(),
                    level,
                    message: redacted_msg,
                    data: redacted_data,
                });
            },
        )
        .map_err(|e| format!("failed to bind __host_log: {e}"))?;
        globals
            .set("__host_log", log_fn)
            .map_err(|e| format!("failed to set __host_log: {e}"))?;

        let fetch_fn = Function::new(
            js_ctx.clone(),
            Async(move |req_json: String| {
                let client = Arc::clone(&http_client);
                let patterns = Arc::clone(&allowed_patterns);
                async move {
                    let parsed: HttpBridgeRequest = match serde_json::from_str(&req_json) {
                        Ok(r) => r,
                        Err(e) => {
                            return serde_json::json!({
                                "error": format!("invalid fetch request: {e}")
                            })
                            .to_string();
                        }
                    };
                    match execute_http_request(&client, &patterns, parsed).await {
                        Ok(resp) => serde_json::json!({ "response": resp }).to_string(),
                        Err(err) => serde_json::json!({ "error": err }).to_string(),
                    }
                }
            }),
        )
        .map_err(|e| format!("failed to bind __host_fetch: {e}"))?;
        globals
            .set("__host_fetch", fetch_fn)
            .map_err(|e| format!("failed to set __host_fetch: {e}"))?;

        let resolve_fn = Function::new(js_ctx.clone(), move |json_out: String| {
            if let Ok(mut guard) = result_slot_ok.lock() {
                *guard = Some(Ok(json_out));
            }
        })
        .map_err(|e| format!("failed to bind __host_resolve: {e}"))?;
        globals
            .set("__host_resolve", resolve_fn)
            .map_err(|e| format!("failed to set __host_resolve: {e}"))?;

        let reject_fn = Function::new(js_ctx.clone(), move |err_msg: String| {
            if let Ok(mut guard) = result_slot_err.lock() {
                *guard = Some(Err(err_msg));
            }
        })
        .map_err(|e| format!("failed to bind __host_reject: {e}"))?;
        globals
            .set("__host_reject", reject_fn)
            .map_err(|e| format!("failed to set __host_reject: {e}"))?;

        let eval_res = Module::evaluate(js_ctx.clone(), "__runner__.mjs", runner_source)
            .catch(&js_ctx)
            .map_err(|e| format_caught_error(e))?;
        let _ = eval_res;
        Ok(())
    })
    .await?;

    // Drive all pending promises & async host calls to completion
    rt.idle().await;

    let final_res = result_slot
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| Err("plugin finished without returning a result".to_string()));
    final_res
}

fn format_caught_error(err: rquickjs::CaughtError<'_>) -> String {
    match err {
        rquickjs::CaughtError::Exception(ex) => {
            let msg = ex.message().unwrap_or_else(|| "JS exception".to_string());
            if let Some(stack) = ex.stack() {
                let first_line = stack.lines().next().unwrap_or("");
                if !first_line.is_empty() {
                    return format!("{msg} ({first_line})");
                }
            }
            msg
        }
        rquickjs::CaughtError::Value(v) => format!("JS threw value: {:?}", v),
        rquickjs::CaughtError::Error(e) => e.to_string(),
    }
}

fn build_runner_module(entry_specifier: &str) -> String {
    let escaped_spec = serde_json::to_string(entry_specifier).unwrap_or_else(|_| "\"./index.js\"".into());
    format!(
        r#"
import * as pluginMod from {escaped_spec};

(async () => {{
  try {{
    const boot = JSON.parse(globalThis.__PLUGIN_BOOTSTRAP_JSON__);
    const stateStore = Object.assign({{}}, boot.state || {{}});

    const emitLog = (level, message, data) => {{
      const msg = typeof message === 'string' ? message : String(message);
      let dataJson = '';
      if (data !== undefined) {{
        try {{
          dataJson = JSON.stringify(data);
        }} catch (_) {{
          dataJson = JSON.stringify(String(data));
        }}
      }}
      globalThis.__host_log(level, msg, dataJson);
    }};

    const ctx = {{
      config: Object.freeze(Object.assign({{}}, boot.config || {{}})),
      window: Object.freeze(Object.assign({{}}, boot.window || {{}})),
      locale: boot.locale || 'zh-CN',
      http: {{
        async fetch(url, options = {{}}) {{
          const reqPayload = Object.assign({{}}, options || {{}}, {{ url: String(url) }});
          const raw = await globalThis.__host_fetch(JSON.stringify(reqPayload));
          const parsed = JSON.parse(raw);
          if (parsed.error) {{
            throw new Error(parsed.error);
          }}
          const r = parsed.response;
          return {{
            status: r.status,
            ok: r.ok,
            headers: r.headers || {{}},
            text() {{ return r.body; }},
            json() {{ return JSON.parse(r.body); }},
          }};
        }},
      }},
      state: {{
        get(key) {{
          return Object.prototype.hasOwnProperty.call(stateStore, key) ? stateStore[key] : null;
        }},
        set(key, value) {{
          stateStore[String(key)] = value;
        }},
        delete(key) {{
          delete stateStore[String(key)];
        }},
      }},
      log: {{
        debug(msg, data) {{ emitLog('debug', msg, data); }},
        info(msg, data) {{ emitLog('info', msg, data); }},
        warn(msg, data) {{ emitLog('warn', msg, data); }},
        error(msg, data) {{ emitLog('error', msg, data); }},
      }},
    }};

    const target = pluginMod.default && typeof pluginMod.default === 'object' ? pluginMod.default : pluginMod;
    const syncFn = typeof pluginMod.sync === 'function' ? pluginMod.sync : target.sync;
    const testFn = typeof pluginMod.testConnection === 'function' ? pluginMod.testConnection : target.testConnection;

    if (boot.operation === 'test') {{
      if (typeof testFn === 'function') {{
        const res = await testFn(ctx);
        const ok = Boolean(res && res.ok);
        const message = res && res.message ? String(res.message) : (ok ? 'OK' : 'Connection test failed');
        globalThis.__host_resolve(JSON.stringify({{
          usedDryRunSync: false,
          ok,
          message,
          items: [],
        }}));
      }} else {{
        if (typeof syncFn !== 'function') {{
          throw new Error('Plugin must export a sync(ctx) function');
        }}
        const res = await syncFn(ctx);
        if (!res || typeof res !== 'object') {{
          throw new Error('sync(ctx) must return an object');
        }}
        globalThis.__host_resolve(JSON.stringify({{
          usedDryRunSync: true,
          ok: true,
          message: '',
          mode: res.mode || 'full',
          items: Array.isArray(res.items) ? res.items : [],
        }}));
      }}
    }} else {{
      if (typeof syncFn !== 'function') {{
        throw new Error('Plugin must export a sync(ctx) function');
      }}
      const res = await syncFn(ctx);
      if (!res || typeof res !== 'object') {{
        throw new Error('sync(ctx) must return an object');
      }}
      globalThis.__host_resolve(JSON.stringify({{
        mode: res.mode || 'full',
        notModified: Boolean(res.notModified),
        items: Array.isArray(res.items) ? res.items : [],
        nextState: stateStore,
      }}));
    }}
  }} catch (err) {{
    const msg = err && err.message ? String(err.message) : String(err);
    globalThis.__host_reject(msg);
  }}
}})();
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;
    use axum::Router;
    use tokio::net::TcpListener;
    use uuid::Uuid;

    use crate::plugins::registry::load_plugin_from_dir;

    #[tokio::test]
    async fn runs_js_plugin_with_http_state_redaction_and_permissions() {
        // Start a local mock intranet meeting server
        let app = Router::new().route(
            "/api/meetings",
            get(|| async {
                axum::Json(serde_json::json!({
                    "meetings": [
                        {
                            "id": "m-101",
                            "subject": "Architecture Review",
                            "room": "Room 302",
                            "start": "2026-12-15T10:00:00+08:00",
                            "end": "2026-12-15T11:00:00+08:00"
                        }
                    ]
                }))
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let dir = std::env::temp_dir().join(format!("dc-runtime-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&dir).unwrap();

        let manifest = serde_json::json!({
            "apiVersion": 1,
            "id": "mock-intranet",
            "name": "Mock Intranet",
            "version": "1.0.0",
            "entry": "index.js",
            "permissions": {
                "network": [format!("http://127.0.0.1:{}/*", addr.port())]
            },
            "configSchema": [
                { "key": "baseUrl", "type": "string", "label": "URL", "required": true },
                { "key": "token", "type": "secret", "label": "Token", "required": true }
            ]
        });
        fs::write(
            dir.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let script = r#"
import { mapMeeting } from './mapper.js';

export async function sync(ctx) {
  ctx.log.info(`Syncing with token ${ctx.config.token}`);
  const prevCursor = ctx.state.get('cursor') || '0';
  const res = await ctx.http.fetch(`${ctx.config.baseUrl}/api/meetings`, {
    headers: { Authorization: `Bearer ${ctx.config.token}` },
    query: { cursor: prevCursor }
  });
  const data = res.json();
  ctx.state.set('cursor', '1');
  return {
    mode: 'full',
    items: data.meetings.map(mapMeeting)
  };
}
"#;
        let mapper = r#"
export function mapMeeting(m) {
  return {
    external_id: m.id,
    title: m.subject,
    notes: m.room,
    kind: 'meeting',
    schedule: { kind: 'timed', start_at: m.start, end_at: m.end }
  };
}
"#;
        fs::write(dir.join("index.js"), script).unwrap();
        fs::write(dir.join("mapper.js"), mapper).unwrap();

        let plugin = load_plugin_from_dir(&dir).unwrap();
        let output = run_plugin_sync(PluginExecutionInput {
            plugin: plugin.clone(),
            plugin_config: serde_json::json!({
                "baseUrl": format!("http://127.0.0.1:{}", addr.port()),
                "token": "TOP_SECRET_999"
            }),
            initial_state: serde_json::Map::new(),
            window: PluginWindow::from_now(1_765_000_000, 7, 30),
            locale: "zh-CN".into(),
            allow_insecure_tls: false,
            proxy: crate::domain::ProxySettings::default(),
        })
        .await
        .expect("plugin sync should succeed");

        assert_eq!(output.items_count, 1);
        assert_eq!(output.next_state.get("cursor").and_then(|v| v.as_str()), Some("1"));
        assert_eq!(output.logs.len(), 1);
        assert!(
            output.logs[0].message.contains("[REDACTED]"),
            "secret must be redacted from logs: {}",
            output.logs[0].message
        );
        assert!(!output.logs[0].message.contains("TOP_SECRET_999"));

        // Dry-run testConnection fallback (no testConnection exported)
        let test_out = run_plugin_test(PluginExecutionInput {
            plugin: plugin.clone(),
            plugin_config: serde_json::json!({
                "baseUrl": format!("http://127.0.0.1:{}", addr.port()),
                "token": "TOP_SECRET_999"
            }),
            initial_state: serde_json::Map::new(),
            window: PluginWindow::from_now(1_765_000_000, 7, 30),
            locale: "zh-CN".into(),
            allow_insecure_tls: false,
            proxy: crate::domain::ProxySettings::default(),
        })
        .await;
        assert!(test_out.ok);
        assert!(test_out.used_dry_run_sync);
        assert_eq!(test_out.total_items, 1);
        assert_eq!(test_out.preview_items[0].title, "Architecture Review");

        // Disallowed domain is blocked by permissions.network
        let denied = run_plugin_sync(PluginExecutionInput {
            plugin,
            plugin_config: serde_json::json!({
                "baseUrl": "https://evil.example.org",
                "token": "TOP_SECRET_999"
            }),
            initial_state: serde_json::Map::new(),
            window: PluginWindow::from_now(1_765_000_000, 7, 30),
            locale: "zh-CN".into(),
            allow_insecure_tls: false,
            proxy: crate::domain::ProxySettings::default(),
        })
        .await
        .unwrap_err();
        assert!(denied.0.contains("network access denied"));

        let _ = fs::remove_dir_all(&dir);
    }
}
