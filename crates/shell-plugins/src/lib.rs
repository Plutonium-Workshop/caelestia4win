//! Plugin host for the sandboxed declarative plugin format in `shell-core`.
//! Plugins are JSON manifests only: the host validates and caches them and
//! never loads executable code.

use shell_core::plugins::{
    load_all_manifests, load_plugins, seed_default_plugins, validate_manifest, PluginContribution, PluginManifest,
    SafeTarget,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct PluginHost {
    pub dir: PathBuf,
    pub manifests: Vec<PluginManifest>,
    pub errors: Vec<String>,
    pub disabled: Vec<String>,
    pub enabled: bool,
}

impl PluginHost {
    pub fn new(dir: PathBuf) -> Self {
        let _ = seed_default_plugins(&dir);
        Self { dir, manifests: Vec::new(), errors: Vec::new(), disabled: Vec::new(), enabled: true }
    }

    /// Reloads manifests from disk, respecting the enabled flag and disabled ids.
    pub fn refresh(&mut self, enabled: bool, disabled: &[String]) {
        self.enabled = enabled;
        self.disabled = disabled.to_vec();
        if !enabled {
            self.manifests.clear();
            self.errors.clear();
            return;
        }
        let (m, e) = load_plugins(&self.dir, disabled);
        self.manifests = m;
        self.errors = e;
    }

    /// All manifests with validity results (including disabled ones) for Nexus.
    pub fn all(&self) -> Vec<Result<PluginManifest, String>> {
        load_all_manifests(&self.dir)
    }

    pub fn contribution_count(&self) -> usize {
        self.manifests.iter().map(|m| m.contributions.len()).sum()
    }

    pub fn note_widgets(&self) -> Vec<(&PluginManifest, &str, &str)> {
        let mut out = Vec::new();
        for m in &self.manifests {
            for c in &m.contributions {
                if let PluginContribution::NoteWidget { title, body } = c {
                    out.push((m, title.as_str(), body.as_str()));
                }
            }
        }
        out
    }

    /// Launcher commands contributed by plugins, as (plugin, name, description, icon, target).
    pub fn launcher_commands(&self) -> Vec<(&PluginManifest, &str, &str, Option<&str>, SafeTarget)> {
        let mut out = Vec::new();
        for m in &self.manifests {
            for c in &m.contributions {
                if let PluginContribution::LauncherCommand { name, description, icon, url } = c {
                    if let Some(t) = shell_core::plugins::validate_target(url) {
                        out.push((m, name.as_str(), description.as_str(), icon.as_deref(), t));
                    }
                }
            }
        }
        out
    }

    pub fn quick_links(&self) -> Vec<(&PluginManifest, &str, &str, Option<&str>, SafeTarget)> {
        let mut out = Vec::new();
        for m in &self.manifests {
            for c in &m.contributions {
                if let PluginContribution::QuickLink { label, description, icon, url } = c {
                    if let Some(t) = shell_core::plugins::validate_target(url) {
                        out.push((m, label.as_str(), description.as_str(), icon.as_deref(), t));
                    }
                }
            }
        }
        out
    }

    /// Writes a validated manifest JSON file into the plugin directory.
    /// Returns the file path. Used by "Import" in Nexus.
    pub fn import_file(&self, source: &Path) -> Result<PluginManifest, String> {
        let text = std::fs::read_to_string(source).map_err(|e| e.to_string())?;
        let m: PluginManifest = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        validate_manifest(&m)?;
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let safe_id: String = m.id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' }).collect();
        let target = self.dir.join(format!("{safe_id}.json"));
        let json = serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?;
        std::fs::write(&target, json).map_err(|e| e.to_string())?;
        Ok(m)
    }

    pub fn remove_plugin(&self, id: &str) -> bool {
        let all = load_all_manifests(&self.dir);
        for item in all {
            if let Ok(m) = item {
                if m.id == id {
                    let path = self.dir.join(format!("{}.json", m.id));
                    if std::fs::remove_file(&path).is_ok() {
                        return true;
                    }
                    // Fall back to scanning for the file that declares this id.
                    if let Ok(rd) = std::fs::read_dir(&self.dir) {
                        for e in rd.flatten() {
                            let p = e.path();
                            if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("json")).unwrap_or(false) {
                                if let Ok(t) = std::fs::read_to_string(&p) {
                                    if let Ok(parsed) = serde_json::from_str::<PluginManifest>(&t) {
                                        if parsed.id == id {
                                            if std::fs::remove_file(&p).is_ok() {
                                                return true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        false
    }
}

/// URL to open for a validated plugin target.
pub fn target_url(t: &SafeTarget) -> &str {
    match t {
        SafeTarget::Web(u) | SafeTarget::Mail(u) | SafeTarget::Settings(u) => u,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_seeds_and_loads_default_plugin() {
        let dir = std::env::temp_dir().join(format!("caelestia-plugin-test-{}", std::process::id()));
        let mut host = PluginHost::new(dir.clone());
        host.refresh(true, &[]);
        assert!(!host.manifests.is_empty());
        assert!(host.errors.is_empty());
        assert!(host.contribution_count() >= 4);
        host.refresh(true, &["caelestia.quicklinks".into()]);
        assert!(host.manifests.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
