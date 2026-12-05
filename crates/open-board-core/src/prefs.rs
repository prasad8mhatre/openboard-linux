use serde::{Deserialize, Serialize};
use std::path::Path;

/// Lightweight JSON preferences stored alongside or in XDG_CONFIG_HOME.
/// Secrets belong in `org.freedesktop.secrets` (libsecret / oo7), never here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prefs {
    /// `"system"`, `"omarchy"`, `"light"`, or `"dark"`.
    pub theme_mode: String,
    /// `"system"`, `"omarchy"`, `"blue"`, `"purple"`, `"pink"`, `"red"`, `"orange"`, `"green"`, `"teal"`, `"slate"`.
    pub accent: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            theme_mode: "system".to_string(),
            accent: "system".to_string(),
        }
    }
}

impl Prefs {
    pub fn load(path: impl AsRef<Path>) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn atomic_prefs_save_and_load() {
        let path = std::env::temp_dir().join(format!("bala-prefs-{}.json", Uuid::new_v4()));
        let prefs = Prefs {
            theme_mode: "omarchy".to_string(),
            accent: "teal".to_string(),
        };
        prefs.save(&path).unwrap();
        let loaded = Prefs::load(&path);
        assert_eq!(loaded, prefs);
        let _ = std::fs::remove_file(&path);
    }
}
