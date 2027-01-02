use super::*;
use serde::Serialize;

#[derive(Default, Deserialize, Serialize)]
pub struct Preferences {
    pub java: Option<PathBuf>,
    directory: Option<PathBuf>,
    #[serde(default)]
    pub antitamper: bool,
}
fn file(app: &AppHandle, hope: bool) -> Result<PathBuf> {
    Ok(app
        .path()
        .app_config_dir()?
        .join(if hope { "hope.json" } else { "pure.json" }))
}
pub fn load(app: &AppHandle, hope: bool) -> Result<Preferences> {
    match fs::read(file(app, hope)?) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e.into()),
    }
}
impl Preferences {
    fn path(&self, app: &AppHandle, hope: bool) -> Result<PathBuf> {
        Ok(self
            .directory
            .clone()
            .unwrap_or(app.path().app_local_data_dir()?.join(if hope {
                "Hope-and-Despair"
            } else {
                "PureSurvive-26.3"
            })))
    }
    pub fn root(&self, app: &AppHandle, hope: bool) -> Result<PathBuf> {
        let path = self.path(app, hope)?;
        fs::create_dir_all(&path).context("无法创建游戏目录")?;
        ensure!(!linked(&path)?, "请选择非链接目录");
        Ok(path)
    }
}
pub fn validate_java(path: &Path, hope: bool) -> Result<()> {
    let major = if hope { "17" } else { "25" };
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    ensure!(
        path.is_absolute() && path.is_file() && matches!(name.as_str(), "java.exe" | "javaw.exe"),
        "请选择 Java {major} 的 bin 目录下的 java.exe 或 javaw.exe"
    );
    let home = path
        .parent()
        .and_then(Path::parent)
        .context("Java 路径错误")?;
    let release =
        fs::read_to_string(home.join("release")).context("找不到 Java 的 release 版本文件")?;
    let field = |key: &str| {
        release
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .unwrap_or("")
            .trim_matches('"')
    };
    ensure!(
        field("JAVA_VERSION=").split(['.', '+', '-']).next() == Some(major)
            && matches!(field("OS_ARCH="), "amd64" | "x86_64"),
        "该整合包需要 Windows x64 Java {major}，请重新选择或恢复自动管理"
    );
    Ok(())
}
#[tauri::command]
pub async fn preferences(
    app: AppHandle,
    hope: bool,
    action: String,
    antitamper: Option<bool>,
) -> Result<Value, String> {
    worker(move || {
        let mut p = load(&app, hope)?;
        if action != "read" {
            let _guard = RUN
                .try_lock()
                .map_err(|_| anyhow!("请先退出游戏或等待安装完成"))?;
            let picker = rfd::FileDialog::new();
            match action.as_str() {
                "java" => {
                    if let Some(path) = picker
                        .set_title("选择 java.exe 或 javaw.exe")
                        .add_filter("Java", &["exe"])
                        .pick_file()
                    {
                        validate_java(&path, hope)?;
                        p.java = Some(path);
                    }
                }
                "directory" => {
                    if let Some(path) = picker.set_title("选择独立的游戏目录").pick_folder()
                    {
                        ensure!(
                            path.parent().is_some()
                                && !linked(&path)?
                                && !path.to_string_lossy().contains(';'),
                            "请选择普通文件夹，路径不能包含分号"
                        );
                        let default = Preferences::default().path(&app, hope)?;
                        let marker = path.join(if hope {
                            ".hope-instance"
                        } else {
                            ".pure-instance"
                        });
                        ensure!(
                            path == default
                                || marker.is_file()
                                || fs::read_dir(&path)?.next().is_none(),
                            "请选择空文件夹或本整合包已使用的目录，以免覆盖已有文件"
                        );
                        if path != default && !marker.exists() {
                            fs::File::create_new(marker)?;
                        }
                        p.directory = (path != default).then_some(path);
                    }
                }
                "resetJava" => p.java = None,
                "resetDirectory" => p.directory = None,
                "antitamper" => {
                    let enabled = antitamper.context("缺少反修改开关状态")?;
                    if enabled {
                        antitamper::ensure_launch_supported(hope)?;
                    }
                    p.antitamper = enabled;
                }
                _ => bail!("未知设置"),
            }
            let target = file(&app, hope)?;
            let parent = target.parent().unwrap();
            fs::create_dir_all(parent)?;
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            serde_json::to_writer(&mut tmp, &p)?;
            tmp.persist(target)?;
        }
        let container = if p.antitamper && !hope {
            antitamper::container_path(&app).ok()
        } else {
            None
        };
        Ok(json!({
            "java": p.java,
            "directory": p.path(&app, hope)?,
            "custom": p.directory.is_some(),
            "antitamper": p.antitamper,
            "antitamperContainer": container
        }))
    })
    .await
}

#[tauri::command]
pub fn register() -> Result<(), String> {
    Command::new("explorer.exe")
        .arg("https://login.mc-user.com:233/a7f5d138b9ab11f18ae302222b001b2b/register")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pack_java_versions() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join("bin");
        fs::create_dir(&bin).unwrap();
        let java = bin.join("javaw.exe");
        fs::write(&java, []).unwrap();
        for (major, hope) in [(17, true), (25, false)] {
            fs::write(
                home.path().join("release"),
                format!("JAVA_VERSION=\"{major}.0.1\"\nOS_ARCH=\"x86_64\""),
            )
            .unwrap();
            assert!(validate_java(&java, hope).is_ok());
            assert!(validate_java(&java, !hope).is_err());
        }
    }

    #[test]
    fn antitamper_setting_defaults_off_for_existing_preferences() {
        let old: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!old.antitamper);
        let enabled: Preferences = serde_json::from_str(r#"{"antitamper":true}"#).unwrap();
        assert!(enabled.antitamper);
        let saved = serde_json::to_string(&enabled).unwrap();
        assert!(saved.contains(r#""antitamper":true"#));
    }
}
