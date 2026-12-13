use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::plugins::manifest::{validate_manifest, PluginManifest};

#[derive(Debug, Clone)]
pub struct InstalledPlugin {
    pub manifest: PluginManifest,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginLoadError {
    pub dir_name: String,
    pub error: String,
}

#[derive(Default)]
struct RegistryState {
    plugins: HashMap<String, InstalledPlugin>,
    errors: Vec<PluginLoadError>,
}

pub struct PluginRegistry {
    plugins_dir: PathBuf,
    inner: RwLock<RegistryState>,
}

impl PluginRegistry {
    pub fn new(plugins_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&plugins_dir);
        let registry = Self {
            plugins_dir,
            inner: RwLock::new(RegistryState::default()),
        };
        registry.reload();
        registry
    }

    pub fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }

    pub fn reload(&self) {
        let mut next = RegistryState::default();
        let _ = fs::create_dir_all(&self.plugins_dir);

        if let Ok(entries) = fs::read_dir(&self.plugins_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let dir_name = entry.file_name().to_string_lossy().to_string();
                // Skip hidden/temp directories
                if dir_name.starts_with('.') {
                    continue;
                }
                match load_plugin_from_dir(&path) {
                    Ok(plugin) => {
                        if next.plugins.contains_key(&plugin.manifest.id) {
                            next.errors.push(PluginLoadError {
                                dir_name,
                                error: format!("duplicate plugin id '{}'", plugin.manifest.id),
                            });
                        } else {
                            next.plugins.insert(plugin.manifest.id.clone(), plugin);
                        }
                    }
                    Err(err) => {
                        next.errors.push(PluginLoadError {
                            dir_name,
                            error: err,
                        });
                    }
                }
            }
        }

        next.errors.sort_by(|a, b| a.dir_name.cmp(&b.dir_name));
        let mut guard = self.inner.write().expect("plugin registry lock poisoned");
        *guard = next;
    }

    pub fn list_installed(&self) -> Vec<InstalledPlugin> {
        let guard = self.inner.read().expect("plugin registry lock poisoned");
        let mut list: Vec<InstalledPlugin> = guard.plugins.values().cloned().collect();
        list.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
        list
    }

    pub fn list_errors(&self) -> Vec<PluginLoadError> {
        let guard = self.inner.read().expect("plugin registry lock poisoned");
        guard.errors.clone()
    }

    pub fn get(&self, plugin_id: &str) -> Option<InstalledPlugin> {
        let guard = self.inner.read().expect("plugin registry lock poisoned");
        guard.plugins.get(plugin_id).cloned()
    }
}

pub fn load_plugin_from_dir(dir: &Path) -> Result<InstalledPlugin, String> {
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.is_file() {
        return Err("manifest.json not found".into());
    }
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("failed to read manifest.json: {e}"))?;
    let manifest: PluginManifest =
        serde_json::from_str(&raw).map_err(|e| format!("invalid manifest.json: {e}"))?;
    validate_manifest(&manifest, Some(dir))?;
    Ok(InstalledPlugin {
        manifest,
        dir: dir.to_path_buf(),
    })
}
