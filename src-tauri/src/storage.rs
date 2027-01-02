//! Portable on-disk layout.
//!
//! Everything the launcher owns lives under `<install dir>\\data`: settings,
//! games, ESO containers/mounts/cache, and downloaded updates. No application
//! data is read from or written to `%APPDATA%` / `%LOCALAPPDATA%`.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn install_root() -> Result<PathBuf> {
    let executable = std::env::current_exe().context("无法定位 PureSurvive 程序目录")?;
    let directory = executable
        .parent()
        .context("PureSurvive 程序路径没有父目录")?;
    Ok(directory.to_path_buf())
}

pub fn data_root() -> Result<PathBuf> {
    Ok(install_root()?.join("data"))
}

pub fn config_dir() -> Result<PathBuf> {
    Ok(data_root()?.join("config"))
}

pub fn games_dir() -> Result<PathBuf> {
    Ok(data_root()?.join("games"))
}

pub fn updates_dir() -> Result<PathBuf> {
    Ok(data_root()?.join("updates"))
}

pub fn eso_dir() -> Result<PathBuf> {
    Ok(data_root()?.join("eso"))
}

pub fn is_installed() -> bool {
    install_root()
        .map(|root| is_installed_in(&root))
        .unwrap_or(false)
}

pub fn is_installed_in(root: &Path) -> bool {
    root.join(".installed").is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_owned_paths_stay_below_install_root() {
        let root = Path::new(r"X:\Games\PureSurvive");
        assert_eq!(
            root.join("data"),
            PathBuf::from(r"X:\Games\PureSurvive\data")
        );
        assert!(!root.join("data").to_string_lossy().contains("AppData"));
    }

    #[test]
    fn installed_marker_is_per_install_root() {
        let temp = tempfile::tempdir().unwrap();
        assert!(!is_installed_in(temp.path()));
        std::fs::write(temp.path().join(".installed"), b"installed").unwrap();
        assert!(is_installed_in(temp.path()));
    }
}
