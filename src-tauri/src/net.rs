use std::time::Duration;

use crate::domain::{DomainError, ProxyMode, ProxySettings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyScope {
    Updates,
    Feeds,
    Plugins,
    Ai,
}

impl ProxySettings {
    pub fn scope_enabled(&self, scope: ProxyScope) -> bool {
        match scope {
            ProxyScope::Updates => self.scopes.updates,
            ProxyScope::Feeds => self.scopes.feeds,
            ProxyScope::Plugins => self.scopes.plugins,
            ProxyScope::Ai => self.scopes.ai,
        }
    }
}

pub fn validate_proxy_settings(settings: &ProxySettings) -> Result<(), DomainError> {
    if settings.mode != ProxyMode::Custom {
        return Ok(());
    }
    let trimmed = settings.url.trim();
    if trimmed.is_empty() {
        return Err(DomainError::Validation(
            "proxy URL cannot be empty when custom proxy is selected".into(),
        ));
    }
    let parsed = url::Url::parse(trimmed).map_err(|e| {
        DomainError::Validation(format!("invalid proxy URL: {e}"))
    })?;
    match parsed.scheme() {
        "http" | "https" | "socks5" | "socks5h" => {}
        other => {
            return Err(DomainError::Validation(format!(
                "unsupported proxy scheme '{other}' (use http://, https://, socks5://, or socks5h://)"
            )));
        }
    }
    if parsed.host_str().is_none() {
        return Err(DomainError::Validation(
            "proxy URL must include a host".into(),
        ));
    }
    reqwest::Proxy::all(trimmed).map_err(|e| {
        DomainError::Validation(format!("invalid proxy URL: {e}"))
    })?;
    Ok(())
}

pub fn build_http_client(
    settings: &ProxySettings,
    scope: ProxyScope,
    timeout: Duration,
    allow_insecure_tls: bool,
) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(timeout)
        .danger_accept_invalid_certs(allow_insecure_tls);

    match settings.mode {
        ProxyMode::Direct => {
            builder = builder.no_proxy();
        }
        ProxyMode::System => {
            if !settings.scope_enabled(scope) {
                builder = builder.no_proxy();
            }
        }
        ProxyMode::Custom => {
            if settings.scope_enabled(scope) {
                let trimmed = settings.url.trim();
                if trimmed.is_empty() {
                    builder = builder.no_proxy();
                } else {
                    let proxy = reqwest::Proxy::all(trimmed)
                        .map_err(|e| format!("invalid proxy URL: {e}"))?;
                    builder = builder.proxy(proxy);
                }
            } else {
                builder = builder.no_proxy();
            }
        }
    }

    builder
        .build()
        .map_err(|e| format!("failed to build http client: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ProxyScopes;

    #[test]
    fn validates_custom_proxy_urls() {
        assert!(validate_proxy_settings(&ProxySettings {
            mode: ProxyMode::System,
            url: String::new(),
            scopes: ProxyScopes::default(),
        })
        .is_ok());

        assert!(validate_proxy_settings(&ProxySettings {
            mode: ProxyMode::Direct,
            url: "not-a-url".into(),
            scopes: ProxyScopes::default(),
        })
        .is_ok());

        for valid in [
            "http://127.0.0.1:7890",
            "https://proxy.example.com:8443",
            "socks5://127.0.0.1:1080",
            "socks5h://user:pass@127.0.0.1:1080",
        ] {
            assert!(
                validate_proxy_settings(&ProxySettings {
                    mode: ProxyMode::Custom,
                    url: valid.into(),
                    scopes: ProxyScopes::default(),
                })
                .is_ok(),
                "expected valid proxy URL: {valid}"
            );
        }

        for invalid in ["", "   ", "ftp://127.0.0.1:21", "127.0.0.1:7890", "http://"] {
            assert!(
                validate_proxy_settings(&ProxySettings {
                    mode: ProxyMode::Custom,
                    url: invalid.into(),
                    scopes: ProxyScopes::default(),
                })
                .is_err(),
                "expected invalid proxy URL: {invalid}"
            );
        }
    }

    #[test]
    fn builds_scoped_http_clients_for_all_modes() {
        let cfg = ProxySettings {
            mode: ProxyMode::Custom,
            url: "http://127.0.0.1:7890".into(),
            scopes: ProxyScopes {
                updates: true,
                feeds: false,
                plugins: false,
                ai: true,
            },
        };
        assert!(cfg.scope_enabled(ProxyScope::Updates));
        assert!(!cfg.scope_enabled(ProxyScope::Feeds));
        assert!(!cfg.scope_enabled(ProxyScope::Plugins));
        assert!(cfg.scope_enabled(ProxyScope::Ai));

        assert!(build_http_client(&cfg, ProxyScope::Updates, Duration::from_secs(5), false).is_ok());
        assert!(build_http_client(&cfg, ProxyScope::Feeds, Duration::from_secs(5), false).is_ok());
        assert!(build_http_client(&cfg, ProxyScope::Plugins, Duration::from_secs(5), true).is_ok());
        assert!(build_http_client(&cfg, ProxyScope::Ai, Duration::from_secs(5), false).is_ok());

        let direct = ProxySettings {
            mode: ProxyMode::Direct,
            url: String::new(),
            scopes: ProxyScopes::default(),
        };
        assert!(build_http_client(&direct, ProxyScope::Updates, Duration::from_secs(5), false).is_ok());
    }
}
