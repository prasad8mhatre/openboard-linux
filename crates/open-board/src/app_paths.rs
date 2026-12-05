use std::path::{Path, PathBuf};

pub const APP_SLUG: &str = "open-board";
pub const APP_ID: &str = "app.bala.open_board";
pub const APP_NAME: &str = "OpenBoard";

pub fn store_path() -> PathBuf {
    if let Ok(custom) = std::env::var("APP_STORE")
        && !custom.is_empty()
    {
        return PathBuf::from(custom);
    }
    xdg_data_dir().join(format!("{APP_SLUG}.db"))
}

pub fn prefs_path() -> PathBuf {
    if is_test_store() {
        return PathBuf::from(format!("{}.settings.json", store_path().display()));
    }
    xdg_config_dir().join("settings.json")
}

/// Snapshot and self-test modes only run against an explicit `APP_STORE` inside `/tmp` or `$TMPDIR`,
/// never against the user's real database in `~/.local/share/`.
pub fn is_test_store() -> bool {
    let Ok(custom) = std::env::var("APP_STORE") else {
        return false;
    };
    if custom.is_empty() {
        return false;
    }
    let path = Path::new(&custom);
    let tmp = std::env::temp_dir();
    path.starts_with(&tmp) || path.starts_with("/tmp")
}

fn xdg_data_dir() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(APP_SLUG)
}

fn xdg_config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(APP_SLUG)
}
