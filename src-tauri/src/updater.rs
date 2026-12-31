use super::*;
use semver::Version;
use std::io::Read;

const REPO: &str = "Duanruian/PureSurvive_Launcher";
const ZIP: &str = "PureSurvive-Windows-x64.zip";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

fn release(v: &Value) -> Result<(Version, FileSpec)> {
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
    let asset = v["assets"]
        .as_array()
        .and_then(|a| a.iter().find(|f| f["name"] == ZIP))
        .context("发行版缺少 Windows x64 压缩包")?;
    let url = format!("https://github.com/{REPO}/releases/download/{tag}/{ZIP}");
    ensure!(asset["browser_download_url"] == url, "下载地址不匹配");
    let hash = asset["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("缺少 SHA-256")?;
    ensure!(
        hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
        "无效 SHA-256"
    );
    Ok((
        version,
        FileSpec {
            path: ZIP.into(),
            url,
            hash: hash.into(),
        },
    ))
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!("PureSurvive/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .build()?)
}
fn latest(http: &Client) -> Result<(Version, FileSpec)> {
    let res = http
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .timeout(Duration::from_secs(15))
        .send()?
        .error_for_status()?;
    release(&res.json()?)
}
fn download(http: &Client, asset: &FileSpec, dir: &Path) -> Result<()> {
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
            tmp.persist(dir.join(ZIP))?;
            Ok(())
        };
        match attempt() {
            Ok(()) => return Ok(()),
            Err(e) => error = e,
        }
    }
    Err(error)
}

#[tauri::command]
pub async fn launcher_update(app: AppHandle, requested: String) -> Result<Value, String> {
    worker(move || {
        let http = client()?;
        let (version, asset) = latest(&http)?;
        let newer = version > Version::parse(CURRENT)?;
        if !requested.is_empty() {
            ensure!(
                newer && requested == version.to_string(),
                "发行版已变化，请重新检查"
            );
            let dir = app
                .path()
                .download_dir()?
                .join(format!("PureSurvive-{version}"));
            fs::create_dir_all(&dir)?;
            download(&http, &asset, &dir)?;
            Command::new("explorer.exe").arg(&dir).spawn()?;
        }
        Ok(json!({"current":CURRENT,"latest":version.to_string(),"newer":newer}))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_release() {
        let mut v = json!({"draft":false,"prerelease":false,"tag_name":"v0.10.0","assets":[{"name":ZIP,"browser_download_url":format!("https://github.com/{REPO}/releases/download/v0.10.0/{ZIP}"),"digest":format!("sha256:{}","a".repeat(64))}]});
        assert!(release(&v).unwrap().0 > Version::parse("0.2.0").unwrap());
        v["assets"][0]["digest"] = Value::Null;
        assert!(release(&v).is_err());
    }
    #[test]
    #[ignore]
    fn live_download() {
        let http = client().unwrap();
        let (version, asset) = latest(&http).unwrap();
        assert_eq!(version.to_string(), CURRENT);
        let dir = tempfile::tempdir().unwrap();
        download(&http, &asset, dir.path()).unwrap();
        assert!(asset.valid(&fs::read(dir.path().join(ZIP)).unwrap()));
    }
}
