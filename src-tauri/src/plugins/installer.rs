use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::plugins::manifest::{is_valid_plugin_id, validate_manifest, PluginManifest};
use crate::plugins::registry::{load_plugin_from_dir, InstalledPlugin, PluginRegistry};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginInspectResult {
    pub manifest: PluginManifest,
    pub is_upgrade: bool,
    pub existing_version: Option<String>,
    pub wildcard_network: bool,
}

pub fn inspect_package(
    package_path: &Path,
    registry: &PluginRegistry,
) -> Result<PluginInspectResult, String> {
    let staging = stage_package_to_temp(package_path, registry.plugins_dir())?;
    let res = (|| {
        let plugin = load_plugin_from_dir(&staging.root)?;
        let existing = registry.get(&plugin.manifest.id);
        let wildcard_network = plugin
            .manifest
            .permissions
            .network
            .iter()
            .any(|p| p.trim() == "*");
        Ok(PluginInspectResult {
            manifest: plugin.manifest,
            is_upgrade: existing.is_some(),
            existing_version: existing.map(|p| p.manifest.version),
            wildcard_network,
        })
    })();
    staging.cleanup();
    res
}

pub fn install_package(
    package_path: &Path,
    registry: &PluginRegistry,
) -> Result<InstalledPlugin, String> {
    let staging = stage_package_to_temp(package_path, registry.plugins_dir())?;
    let install_res = (|| {
        let plugin = load_plugin_from_dir(&staging.root)?;
        validate_manifest(&plugin.manifest, Some(&staging.root))?;

        let target_dir = registry.plugins_dir().join(&plugin.manifest.id);
        let backup_dir = registry
            .plugins_dir()
            .join(format!(".backup-{}-{}", plugin.manifest.id, Uuid::now_v7()));

        // Move existing plugin dir aside so upgrades are atomic/recoverable
        let had_existing = target_dir.exists();
        if had_existing {
            fs::rename(&target_dir, &backup_dir)
                .map_err(|e| format!("failed to back up existing plugin: {e}"))?;
        }

        if let Err(e) = copy_dir_recursive(&staging.root, &target_dir) {
            let _ = fs::remove_dir_all(&target_dir);
            if had_existing {
                let _ = fs::rename(&backup_dir, &target_dir);
            }
            return Err(format!("failed to copy plugin files: {e}"));
        }

        if had_existing {
            let _ = fs::remove_dir_all(&backup_dir);
        }

        registry.reload();
        registry
            .get(&plugin.manifest.id)
            .ok_or_else(|| "plugin installed but failed to reload".into())
    })();
    staging.cleanup();
    install_res
}

pub fn uninstall_plugin(plugin_id: &str, registry: &PluginRegistry) -> Result<(), String> {
    if !is_valid_plugin_id(plugin_id) {
        return Err(format!("invalid plugin id '{plugin_id}'"));
    }
    let target_dir = registry.plugins_dir().join(plugin_id);
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .map_err(|e| format!("failed to remove plugin directory: {e}"))?;
    }
    registry.reload();
    Ok(())
}

pub fn inspect_zip_bytes(
    bytes: &[u8],
    registry: &PluginRegistry,
) -> Result<PluginInspectResult, String> {
    let temp_zip = write_temp_zip(bytes, registry.plugins_dir())?;
    let res = inspect_package(&temp_zip, registry);
    let _ = fs::remove_file(&temp_zip);
    res
}

pub fn install_zip_bytes(
    bytes: &[u8],
    registry: &PluginRegistry,
) -> Result<InstalledPlugin, String> {
    let temp_zip = write_temp_zip(bytes, registry.plugins_dir())?;
    let res = install_package(&temp_zip, registry);
    let _ = fs::remove_file(&temp_zip);
    res
}

fn write_temp_zip(bytes: &[u8], plugins_dir: &Path) -> Result<PathBuf, String> {
    const MAX_ARCHIVE_BYTES: usize = 20 * 1024 * 1024;
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err("plugin archive exceeds 20 MB limit".into());
    }
    fs::create_dir_all(plugins_dir)
        .map_err(|e| format!("failed to create plugins directory: {e}"))?;
    let temp_zip = plugins_dir.join(format!(".upload-{}.zip", Uuid::now_v7()));
    fs::write(&temp_zip, bytes).map_err(|e| format!("failed to stage zip archive: {e}"))?;
    Ok(temp_zip)
}

struct StagingDir {
    temp_base: PathBuf,
    root: PathBuf,
}

impl StagingDir {
    fn cleanup(&self) {
        let _ = fs::remove_dir_all(&self.temp_base);
    }
}

fn stage_package_to_temp(package_path: &Path, plugins_dir: &Path) -> Result<StagingDir, String> {
    if !package_path.exists() {
        return Err(format!("path does not exist: {}", package_path.display()));
    }
    fs::create_dir_all(plugins_dir)
        .map_err(|e| format!("failed to create plugins directory: {e}"))?;

    let temp_base = plugins_dir.join(format!(".staging-{}", Uuid::now_v7()));
    fs::create_dir_all(&temp_base).map_err(|e| format!("failed to create staging dir: {e}"))?;

    let stage_result = if package_path.is_dir() {
        copy_dir_recursive(package_path, &temp_base)
            .map_err(|e| format!("failed to copy plugin directory: {e}"))
    } else if package_path.is_file() {
        extract_zip_safely(package_path, &temp_base)
    } else {
        Err("unsupported plugin package path".into())
    };

    if let Err(err) = stage_result {
        let _ = fs::remove_dir_all(&temp_base);
        return Err(err);
    }

    // Locate manifest.json either at root or inside a single top-level wrapper folder
    let root = resolve_staged_root(&temp_base).map_err(|e| {
        let _ = fs::remove_dir_all(&temp_base);
        e
    })?;

    Ok(StagingDir { temp_base, root })
}

fn resolve_staged_root(base: &Path) -> Result<PathBuf, String> {
    if base.join("manifest.json").is_file() {
        return Ok(base.to_path_buf());
    }
    let mut subdirs = Vec::new();
    let entries = fs::read_dir(base).map_err(|e| format!("failed to read staging dir: {e}"))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "__MACOSX" {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
        }
    }
    if subdirs.len() == 1 && subdirs[0].join("manifest.json").is_file() {
        return Ok(subdirs.remove(0));
    }
    Err("manifest.json not found in package root".into())
}

fn extract_zip_safely(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path).map_err(|e| format!("failed to open archive: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("invalid zip archive: {e}"))?;

    const MAX_FILES: usize = 200;
    const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024; // 20 MB

    if archive.len() > MAX_FILES {
        return Err(format!(
            "plugin archive has too many entries ({} > {})",
            archive.len(),
            MAX_FILES
        ));
    }

    let mut total_bytes: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("failed to read zip entry {i}: {e}"))?;
        let raw_name = entry.name().to_string();
        if raw_name.starts_with("__MACOSX/") || raw_name.ends_with(".DS_Store") {
            continue;
        }
        let rel = sanitize_zip_entry_path(&raw_name)?;
        let out_path = dest.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("failed to create directory '{}': {e}", rel.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create parent dir: {e}"))?;
            }
            let mut out_file = fs::File::create(&out_path)
                .map_err(|e| format!("failed to create file '{}': {e}", rel.display()))?;
            let copied = io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("failed to extract '{}': {e}", rel.display()))?;
            total_bytes = total_bytes.saturating_add(copied);
            if total_bytes > MAX_TOTAL_BYTES {
                return Err("plugin archive exceeds 20 MB uncompressed size limit".into());
            }
        }
    }
    Ok(())
}

fn sanitize_zip_entry_path(raw: &str) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("unsafe path in zip archive: '{raw}'"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("empty path in zip archive: '{raw}'"));
    }
    Ok(clean)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "symlinks are not allowed inside plugin packages",
            ));
        }
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if file_type.is_file() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn rejects_zip_slip_archive() {
        let base = std::env::temp_dir().join(format!("dc-plugin-test-{}", Uuid::now_v7()));
        let plugins_dir = base.join("plugins");
        let zip_path = base.join("evil.zip");
        fs::create_dir_all(&plugins_dir).unwrap();

        {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("../escape.txt", options).unwrap();
            writer.write_all(b"boom").unwrap();
            writer.finish().unwrap();
        }

        let reg = PluginRegistry::new(plugins_dir);
        let err = inspect_package(&zip_path, &reg).unwrap_err();
        assert!(err.contains("unsafe path"));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn installs_upgrades_and_uninstalls_zip_plugin() {
        let base = std::env::temp_dir().join(format!("dc-plugin-test-{}", Uuid::now_v7()));
        let plugins_dir = base.join("plugins");
        let zip_path = base.join("demo.zip");
        fs::create_dir_all(&plugins_dir).unwrap();

        let write_zip = |version: &str| {
            let file = fs::File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("wrapper/manifest.json", options).unwrap();
            let manifest = serde_json::json!({
                "apiVersion": 1,
                "id": "demo-meetings",
                "name": "Demo Meetings",
                "version": version,
                "entry": "index.js",
                "permissions": { "network": ["https://meeting.example.com/*"] }
            });
            writer
                .write_all(serde_json::to_string(&manifest).unwrap().as_bytes())
                .unwrap();
            writer.start_file("wrapper/index.js", options).unwrap();
            writer
                .write_all(b"export async function sync() { return { items: [] }; }")
                .unwrap();
            writer.finish().unwrap();
        };

        let reg = PluginRegistry::new(plugins_dir.clone());
        write_zip("1.0.0");

        let inspect = inspect_package(&zip_path, &reg).unwrap();
        assert!(!inspect.is_upgrade);
        assert_eq!(inspect.manifest.id, "demo-meetings");

        let installed = install_package(&zip_path, &reg).unwrap();
        assert_eq!(installed.manifest.version, "1.0.0");
        assert!(plugins_dir.join("demo-meetings/index.js").is_file());

        // Upgrade to 1.1.0
        write_zip("1.1.0");
        let inspect2 = inspect_package(&zip_path, &reg).unwrap();
        assert!(inspect2.is_upgrade);
        assert_eq!(inspect2.existing_version.as_deref(), Some("1.0.0"));

        let upgraded = install_package(&zip_path, &reg).unwrap();
        assert_eq!(upgraded.manifest.version, "1.1.0");

        uninstall_plugin("demo-meetings", &reg).unwrap();
        assert!(reg.get("demo-meetings").is_none());
        let _ = fs::remove_dir_all(&base);
    }
}
