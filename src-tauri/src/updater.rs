use super::*;
use crate::storage;
use semver::Version;
use std::io::Read;

const REPO: &str = "Duanruian/PureSurvive_Launcher";
const ZIP: &str = "PureSurvive-Windows-x64.zip";
const INSTALLER: &str = "PureSurvive-Setup-x64.exe";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UpdateKind {
    Installer,
    Archive,
}

impl UpdateKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Installer => "installer",
            Self::Archive => "archive",
        }
    }
}

struct UpdateOffer {
    version: Version,
    asset: FileSpec,
    kind: UpdateKind,
}

fn find_asset<'a>(release: &'a Value, name: &str) -> Option<&'a Value> {
    release["assets"]
        .as_array()?
        .iter()
        .find(|asset| asset["name"] == name)
}

fn checked_asset(tag: &str, asset: &Value, name: &str) -> Result<FileSpec> {
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/{name}");
    ensure!(asset["browser_download_url"] == url, "下载地址不匹配");
    let hash = asset["digest"]
        .as_str()
        .and_then(|value| value.strip_prefix("sha256:"))
        .context("缺少 SHA-256")?
        .to_ascii_lowercase();
    ensure!(
        hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "无效 SHA-256"
    );
    Ok(FileSpec {
        path: name.into(),
        url,
        hash,
    })
}

fn release(v: &Value) -> Result<UpdateOffer> {
    ensure!(
        v["draft"] == false && v["prerelease"] == false,
        "非正式版本"
    );
    let tag = v["tag_name"].as_str().context("缺少版本号")?;
    let version = Version::parse(tag.trim_start_matches('v'))?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty() && tag == format!("v{version}"),
        "版本号格式错误"
    );

    // Prefer the versioned installer once a release publishes it. If an
    // installer asset exists but is malformed, fail closed instead of silently
    // falling back to an archive that cannot be installed in place.
    if let Some(asset) = find_asset(v, INSTALLER) {
        return Ok(UpdateOffer {
            version: version.clone(),
            asset: checked_asset(tag, asset, INSTALLER).context("更新安装包元数据无效")?,
            kind: UpdateKind::Installer,
        });
    }
    let asset = find_asset(v, ZIP).context("发行版缺少 Windows x64 安装包或压缩包")?;
    Ok(UpdateOffer {
        version,
        asset: checked_asset(tag, asset, ZIP)?,
        kind: UpdateKind::Archive,
    })
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("PureSurvive/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .build()?)
}

fn latest(http: &Client) -> Result<UpdateOffer> {
    let res = http
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .timeout(Duration::from_secs(15))
        .send()?
        .error_for_status()?;
    release(&res.json()?)
}

fn download(http: &Client, asset: &FileSpec, dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let destination = dir.join(&asset.path);
    let mut error = anyhow!("下载失败");
    for prefix in ["", "https://gh-proxy.com/", "https://ghfast.top/"] {
        let attempt = || -> Result<()> {
            let mut data = Vec::new();
            http.get(format!("{prefix}{}", asset.url))
                .send()?
                .error_for_status()?
                .take(128 * 1024 * 1024)
                .read_to_end(&mut data)?;
            ensure!(asset.valid(&data), "启动器更新包 SHA-256 校验失败");
            let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
            tmp.write_all(&data)?;
            tmp.as_file().sync_all()?;
            if destination.exists() {
                fs::remove_file(&destination).context("无法替换旧更新包")?;
            }
            tmp.persist(&destination)
                .map_err(|persist| persist.error)
                .context("无法保存更新包")?;
            Ok(())
        };
        match attempt() {
            Ok(()) => return Ok(destination),
            Err(e) => error = e,
        }
    }
    Err(error)
}

fn install_update(app: &AppHandle, installer: &Path) -> Result<()> {
    let install_dir = storage::install_root()?;
    let mut command = Command::new(installer);
    command
        .args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/FORCECLOSEAPPLICATIONS",
            "/RELAUNCH=1",
        ])
        .arg(format!("/DIR={}", install_dir.display()))
        .current_dir(installer.parent().context("更新安装包路径无效")?);
    command.spawn().context("无法启动更新安装程序")?;
    let exit_handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        exit_handle.exit(0);
    });
    Ok(())
}

#[tauri::command]
pub async fn launcher_update(app: AppHandle, requested: String) -> Result<Value, String> {
    worker(move || {
        let _run_guard = if requested.is_empty() {
            None
        } else {
            Some(
                RUN.try_lock()
                    .map_err(|_| anyhow!("请先退出游戏或等待安装完成"))?,
            )
        };
        let http = client()?;
        let offer = latest(&http)?;
        let newer = offer.version > Version::parse(CURRENT)?;
        let installed = storage::is_installed();
        let can_install = installed && offer.kind == UpdateKind::Installer;
        let mut installing = false;
        let mut downloaded: Option<PathBuf> = None;

        if !requested.is_empty() {
            ensure!(
                newer && requested == offer.version.to_string(),
                "发行版已变化，请重新检查"
            );
            let dir = storage::updates_dir()?.join(format!("v{}", offer.version));
            let path = download(&http, &offer.asset, &dir)?;
            if can_install {
                install_update(&app, &path)?;
                installing = true;
            } else if let Some(parent) = path.parent() {
                Command::new("explorer.exe").arg(parent).spawn()?;
            }
            downloaded = Some(path);
        }
        Ok(json!({
            "current": CURRENT,
            "latest": offer.version.to_string(),
            "newer": newer,
            "installer": can_install,
            "installing": installing,
            "kind": offer.kind.as_str(),
            "downloaded": downloaded
        }))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release_json() -> Value {
        json!({
            "draft": false,
            "prerelease": false,
            "tag_name": "v0.10.0",
            "assets": [{
                "name": ZIP,
                "browser_download_url": format!("https://github.com/{REPO}/releases/download/v0.10.0/{ZIP}"),
                "digest": format!("sha256:{}", "a".repeat(64))
            }]
        })
    }

    #[test]
    fn validates_and_prefers_the_update_installer_asset() {
        let mut v = release_json();
        let offer = release(&v).unwrap();
        assert!(offer.version > Version::parse("0.2.0").unwrap());
        assert_eq!(offer.kind, UpdateKind::Archive);
        v["assets"].as_array_mut().unwrap().push(json!({
            "name": INSTALLER,
            "browser_download_url": format!("https://github.com/{REPO}/releases/download/v0.10.0/{INSTALLER}"),
            "digest": format!("sha256:{}", "b".repeat(64))
        }));
        let offer = release(&v).unwrap();
        assert_eq!(offer.kind, UpdateKind::Installer);
        assert_eq!(offer.asset.path, INSTALLER);
        assert_eq!(offer.asset.hash, "b".repeat(64));
    }

    #[test]
    fn rejects_release_without_valid_digest_or_installer_url() {
        let mut v = release_json();
        v["assets"][0]["digest"] = Value::Null;
        assert!(release(&v).is_err());

        let mut v = release_json();
        v["assets"].as_array_mut().unwrap().push(json!({
            "name": INSTALLER,
            "browser_download_url": "https://example.invalid/update.exe",
            "digest": format!("sha256:{}", "b".repeat(64))
        }));
        assert!(release(&v).is_err());

        let mut v = release_json();
        v["tag_name"] = json!("v0.10.0-beta.1");
        assert!(release(&v).is_err());
    }

    #[test]
    #[ignore]
    fn live_download() {
        let http = client().unwrap();
        let offer = latest(&http).unwrap();
        assert_eq!(offer.version.to_string(), CURRENT);
        let dir = tempfile::tempdir().unwrap();
        let path = download(&http, &offer.asset, dir.path()).unwrap();
        assert!(offer.asset.valid(&fs::read(path).unwrap()));
    }
}
