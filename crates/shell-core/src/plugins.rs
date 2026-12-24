//! Sandboxed, declarative plugin model. A plugin is a JSON manifest that can
//! contribute read-only notes and URL / shell-location links. No plugin code is
//! ever loaded or executed; every contribution has a fixed, data-only schema
//! and links are validated before they are opened.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub contributions: Vec<PluginContribution>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PluginContribution {
    NoteWidget {
        title: String,
        body: String,
    },
    QuickLink {
        label: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        icon: Option<String>,
        url: String,
    },
    LauncherCommand {
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        icon: Option<String>,
        url: String,
    },
}

/// A validated URL target. Only web links, mail links and Windows Settings
/// URIs are permitted; arbitrary schemes and file execution are rejected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SafeTarget {
    Web(String),
    Mail(String),
    Settings(String),
}

pub fn validate_target(url: &str) -> Option<SafeTarget> {
    let u = url.trim();
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        if u.len() <= 2048 && !u.contains(char::is_whitespace) {
            return Some(SafeTarget::Web(u.to_string()));
        }
        return None;
    }
    if let Some(rest) = lower.strip_prefix("mailto:") {
        if rest.len() <= 512 && rest.contains('@') && !rest.contains(char::is_whitespace) {
            return Some(SafeTarget::Mail(u.to_string()));
        }
        return None;
    }
    if let Some(rest) = lower.strip_prefix("ms-settings:") {
        if rest.len() <= 96 && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Some(SafeTarget::Settings(u.to_string()));
        }
        return None;
    }
    None
}

pub fn validate_manifest(m: &PluginManifest) -> Result<(), String> {
    if m.id.is_empty() || m.id.len() > 64 || !m.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') {
        return Err("plugin id must be 1-64 ASCII letters, digits, '-', '_' or '.'".into());
    }
    if m.name.trim().is_empty() || m.name.len() > 80 {
        return Err("plugin name is required (max 80 chars)".into());
    }
    if m.contributions.len() > 32 {
        return Err("too many plugin contributions (max 32)".into());
    }
    for c in &m.contributions {
        match c {
            PluginContribution::NoteWidget { title, body } => {
                if title.len() > 100 || body.len() > 4000 {
                    return Err("note contribution is too large".into());
                }
            }
            PluginContribution::QuickLink { label, url, .. } | PluginContribution::LauncherCommand { name: label, url, .. } => {
                if label.len() > 80 {
                    return Err("link label is too long".into());
                }
                if validate_target(url).is_none() {
                    return Err(format!("unsafe or unsupported URL in '{label}'"));
                }
            }
        }
    }
    Ok(())
}

pub fn plugin_dir() -> PathBuf {
    crate::paths::data_dir().join("plugins")
}

/// Creates a small bundled plugin on first run so the Plugins page and
/// sandboxed contributions are usable immediately.
pub fn seed_default_plugins(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let manifest_path = dir.join("caelestia.quicklinks.json");
    if !manifest_path.exists() {
        let sample = PluginManifest {
            id: "caelestia.quicklinks".into(),
            name: "Caelestia Quick Links".into(),
            version: "1.0.0".into(),
            author: "Caelestia for Windows".into(),
            description: "Declarative links to Windows settings and the Caelestia project. Demonstrates the sandboxed plugin format: links only, no executable code.".into(),
            contributions: vec![
                PluginContribution::LauncherCommand {
                    name: "Display settings".into(),
                    description: "Open Windows display settings".into(),
                    icon: Some("monitor".into()),
                    url: "ms-settings:display".into(),
                },
                PluginContribution::LauncherCommand {
                    name: "Sound settings".into(),
                    description: "Open Windows sound settings".into(),
                    icon: Some("volume_up".into()),
                    url: "ms-settings:sound".into(),
                },
                PluginContribution::QuickLink {
                    label: "Bluetooth devices".into(),
                    description: "ms-settings:bluetooth".into(),
                    icon: Some("bluetooth".into()),
                    url: "ms-settings:bluetooth".into(),
                },
                PluginContribution::NoteWidget {
                    title: "Plugin note".into(),
                    body: "This card is provided by a sandboxed plugin manifest. Edit or disable it in Nexus → Plugins.".into(),
                },
            ],
        };
        let json = serde_json::to_string_pretty(&sample).map_err(|e| e.to_string())?;
        std::fs::write(&manifest_path, json).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Loads valid manifests from `dir`, ignoring disabled ids and invalid files.
/// Returns (enabled manifests, error strings for the Nexus UI).
pub fn load_plugins(dir: &Path, disabled: &[String]) -> (Vec<PluginManifest>, Vec<String>) {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return (out, errors),
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()).map(|e| !e.eq_ignore_ascii_case("json")).unwrap_or(true) {
            continue;
        }
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        match serde_json::from_str::<PluginManifest>(&text) {
            Ok(m) => match validate_manifest(&m) {
                Ok(()) => {
                    if disabled.iter().any(|d| d == &m.id) {
                        continue;
                    }
                    out.push(m);
                }
                Err(e) => errors.push(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
            },
            Err(e) => errors.push(format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, errors)
}

/// Loads all manifests regardless of enabled state (for the Plugins page).
pub fn load_all_manifests(dir: &Path) -> Vec<Result<PluginManifest, String>> {
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(_) => return out,
    };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()).map(|e| !e.eq_ignore_ascii_case("json")).unwrap_or(true) {
            continue;
        }
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|t| serde_json::from_str::<PluginManifest>(&t).map_err(|e| format!("{}: {e}", path.display())))
            .and_then(|m| validate_manifest(&m).map(|_| m).map_err(|e| format!("{}: {e}", path.display())));
        out.push(parsed);
    }
    out.sort_by(|a, b| match (a, b) {
        (Ok(x), Ok(y)) => x.name.cmp(&y.name),
        _ => std::cmp::Ordering::Equal,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_plugin_targets() {
        assert!(validate_target("https://example.com/docs").is_some());
        assert!(validate_target("ms-settings:display").is_some());
        assert!(validate_target("file:///C:/Windows/System32/cmd.exe").is_none());
        assert!(validate_target("cmd.exe /c calc").is_none());
        assert!(validate_target("javascript:alert(1)").is_none());
    }

    #[test]
    fn manifest_round_trip_and_validation() {
        let json = r#"{
            "id": "demo.links", "name": "Demo",
            "contributions": [
                {"type":"quick_link","label":"Display","url":"ms-settings:display"},
                {"type":"note_widget","title":"Hello","body":"World"}
            ]
        }"#;
        let m: PluginManifest = serde_json::from_str(json).unwrap();
        assert!(validate_manifest(&m).is_ok());
        assert_eq!(m.contributions.len(), 2);
    }
}
