use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::plugins::manifest::url_matches_network_permissions;

pub const MAX_SINGLE_FETCH_TIMEOUT_MS: u64 = 15_000;
pub const MAX_RESPONSE_BYTES: usize = 10 * 1024 * 1024; // 10 MB

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpBridgeRequest {
    pub url: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub headers: Option<HashMap<String, String>>,
    #[serde(default)]
    pub query: Option<HashMap<String, serde_json::Value>>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub json: Option<serde_json::Value>,
    #[serde(default)]
    pub form: Option<HashMap<String, String>>,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpBridgeResponse {
    pub status: u16,
    pub ok: bool,
    pub headers: HashMap<String, String>,
    pub body: String,
}

pub fn build_plugin_http_client(
    allow_insecure_tls: bool,
    proxy: &crate::domain::ProxySettings,
) -> Result<reqwest::Client, String> {
    crate::net::build_http_client(
        proxy,
        crate::net::ProxyScope::Plugins,
        Duration::from_millis(MAX_SINGLE_FETCH_TIMEOUT_MS),
        allow_insecure_tls,
    )
    .map_err(|e| format!("failed to build plugin http client: {e}"))
}

pub async fn execute_http_request(
    client: &reqwest::Client,
    allowed_patterns: &[String],
    req: HttpBridgeRequest,
) -> Result<HttpBridgeResponse, String> {
    if !url_matches_network_permissions(&req.url, allowed_patterns) {
        return Err(format!(
            "network access denied by plugin permissions for URL: {}",
            sanitize_url_for_error(&req.url)
        ));
    }

    let method_str = req
        .method
        .as_deref()
        .unwrap_or("GET")
        .trim()
        .to_ascii_uppercase();
    let method = reqwest::Method::from_bytes(method_str.as_bytes())
        .map_err(|_| format!("unsupported HTTP method: {method_str}"))?;

    let timeout_ms = req
        .timeout_ms
        .unwrap_or(MAX_SINGLE_FETCH_TIMEOUT_MS)
        .clamp(500, MAX_SINGLE_FETCH_TIMEOUT_MS);

    let mut builder = client
        .request(method, &req.url)
        .timeout(Duration::from_millis(timeout_ms));

    if let Some(query) = req.query {
        let pairs: Vec<(String, String)> = query
            .into_iter()
            .filter_map(|(k, v)| match v {
                serde_json::Value::Null => None,
                serde_json::Value::String(s) => Some((k, s)),
                serde_json::Value::Number(n) => Some((k, n.to_string())),
                serde_json::Value::Bool(b) => Some((k, b.to_string())),
                other => Some((k, other.to_string())),
            })
            .collect();
        builder = builder.query(&pairs);
    }

    if let Some(headers) = req.headers {
        for (k, v) in headers {
            builder = builder.header(&k, &v);
        }
    }

    if let Some(json_val) = req.json {
        builder = builder.json(&json_val);
    } else if let Some(form_map) = req.form {
        builder = builder.form(&form_map);
    } else if let Some(body) = req.body {
        builder = builder.body(body);
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| format!("http request failed: {e}"))?;

    // Re-check final URL after any redirects so redirects cannot bypass permissions
    let final_url = resp.url().as_str().to_string();
    if !url_matches_network_permissions(&final_url, allowed_patterns) {
        return Err(format!(
            "redirect target denied by plugin permissions: {}",
            sanitize_url_for_error(&final_url)
        ));
    }

    if let Some(len) = resp.content_length() {
        if len as usize > MAX_RESPONSE_BYTES {
            return Err(format!(
                "response body exceeds {} MB limit",
                MAX_RESPONSE_BYTES / (1024 * 1024)
            ));
        }
    }

    let status = resp.status().as_u16();
    let ok = resp.status().is_success();
    let mut headers_map: HashMap<String, String> = HashMap::new();
    for (name, value) in resp.headers() {
        let key = name.as_str().to_ascii_lowercase();
        let val = value.to_str().unwrap_or_default().to_string();
        headers_map
            .entry(key)
            .and_modify(|existing| {
                existing.push('\n');
                existing.push_str(&val);
            })
            .or_insert(val);
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("failed to read http response body: {e}"))?;
    if bytes.len() > MAX_RESPONSE_BYTES {
        return Err(format!(
            "response body exceeds {} MB limit",
            MAX_RESPONSE_BYTES / (1024 * 1024)
        ));
    }

    let body = String::from_utf8_lossy(&bytes).into_owned();
    Ok(HttpBridgeResponse {
        status,
        ok,
        headers: headers_map,
        body,
    })
}

fn sanitize_url_for_error(raw: &str) -> String {
    match url::Url::parse(raw) {
        Ok(mut u) => {
            u.set_query(None);
            u.set_fragment(None);
            let _ = u.set_password(None);
            u.to_string()
        }
        Err(_) => "<invalid url>".to_string(),
    }
}
