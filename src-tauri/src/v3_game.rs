//! Compose a writable Minecraft game directory for v3: protected roots are
//! NTFS junctions to the read-only Guard mount; logs/saves/options are real
//! writable entries under the separate runtime directory.

use anyhow::{ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct V3GameLayout {
    links: Vec<PathBuf>,
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

impl Drop for V3GameLayout {
    fn drop(&mut self) {
        // remove_dir removes the junction itself, never the WinFsp target.
        for link in self.links.iter().rev() {
            let _ = fs::remove_dir(link);
        }
    }
}

/// Only directory roots are linked into the writable game directory. File
/// roots (agent.jar/java.zip) stay addressed directly on the read-only mount.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn prepare(mount: &Path, writable: &Path, protected_roots: &[String]) -> Result<V3GameLayout> {
    ensure!(mount.is_dir(), "v3 只读挂载目录不存在");
    fs::create_dir_all(writable).context("无法创建 v3 可写运行目录")?;
    let mount_canon = fs::canonicalize(mount).context("无法解析只读挂载目录")?;
    let writable_canon = fs::canonicalize(writable).context("无法解析可写运行目录")?;
    ensure!(
        mount_canon != writable_canon,
        "v3 可写目录不能等于只读挂载目录"
    );
    let mut layout = V3GameLayout { links: Vec::new() };
    for root in protected_roots {
        let source = mount.join(root);
        let metadata = match fs::symlink_metadata(&source) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if !metadata.is_dir() {
            continue;
        }
        let link = writable.join(root);
        if let Some(parent) = link.parent() {
            fs::create_dir_all(parent)?;
        }
        if let Ok(meta) = fs::symlink_metadata(&link) {
            ensure!(
                is_reparse_point(&meta),
                "v3 可写目录中受保护根与普通目录冲突：{}",
                root
            );
            fs::remove_dir(&link).with_context(|| format!("无法移除旧只读链接：{root}"))?;
        }
        #[cfg(windows)]
        {
            let output = Command::new("cmd.exe")
                .args(["/D", "/C", "mklink", "/J"])
                .arg(&link)
                .arg(&source)
                .output()
                .context("无法调用 Windows junction 创建命令")?;
            ensure!(
                output.status.success(),
                "无法为受保护根创建只读 junction：{root}：{}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        #[cfg(not(windows))]
        {
            std::os::unix::fs::symlink(&source, &link)
                .with_context(|| format!("无法创建只读链接：{root}"))?;
        }
        layout.links.push(link);
    }
    Ok(layout)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn links_protected_dirs_only_and_leaves_writable_data_alone() {
        let base = tempfile::tempdir().unwrap();
        let mount = base.path().join("protected-mount");
        let writable = base.path().join("minecraft-runtime");
        fs::create_dir_all(mount.join("mods")).unwrap();
        fs::write(mount.join("mods/approved.jar"), b"approved").unwrap();
        fs::write(mount.join("agent.jar"), b"agent").unwrap();
        let roots = vec!["mods".to_string(), "agent.jar".to_string()];
        {
            let layout = prepare(&mount, &writable, &roots).unwrap();
            assert!(writable.join("mods/approved.jar").is_file());
            assert!(!writable.join("agent.jar").exists());
            assert_eq!(layout.links.len(), 1);
            fs::write(writable.join("options.txt"), b"lang:zh_cn").unwrap();
        }
        assert!(mount.join("mods/approved.jar").is_file());
        assert!(!writable.join("mods").exists());
        assert_eq!(
            fs::read(writable.join("options.txt")).unwrap(),
            b"lang:zh_cn"
        );
    }
}
