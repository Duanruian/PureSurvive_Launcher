#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod peer;
mod release;
mod release_access;
mod settings;
mod storage;
mod updater;
mod antitamper;
mod v3_game;
use anyhow::{anyhow, bail, ensure, Context, Result};
use rayon::prelude::*;
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use sha2::{Sha256, Sha512};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{atomic::Ordering, Mutex},
    time::Duration,
};
use tauri::{AppHandle, Emitter};
const AUTH: &str = "https://auth.mc-user.com:233/a7f5d138b9ab11f18ae302222b001b2b";
const SERVER: &str = "36.140.129.55:25565";
const FILES: &str = include_str!("../files.json");
#[derive(Clone)]
struct Account {
    name: String,
    id: String,
    token: String,
}
static ACCOUNT: Mutex<Option<Account>> = Mutex::new(None);
static RUN: Mutex<()> = Mutex::new(());
async fn worker<T: Send + 'static>(
    f: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|_| "后台任务异常")?
        .map_err(|e| format!("{e:#}"))
}
#[tauri::command]
async fn login(username: String, password: String) -> Result<String, String> {
    worker(move||{
let response=Client::builder().timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build()?.post(format!("{AUTH}/authserver/authenticate")).json(&json!({"agent":{"name":"Minecraft","version":1},"username":username.trim(),"password":password})).send().context("无法连接统一通行证")?;
ensure!(response.status().is_success(),"统一通行证登录失败（{}），请检查账号、密码与角色绑定",response.status());
let v:Value=response.json()?;let profile=&v["selectedProfile"];
let name=profile["name"].as_str().context("未找到已绑定的游戏角色")?.to_owned();
let id=profile["id"].as_str().context("缺少角色 ID")?.to_owned();let token=v["accessToken"].as_str().context("缺少登录凭据")?.to_owned();
*ACCOUNT.lock().unwrap()=Some(Account{name:name.clone(),id,token});Ok(name)
}).await
}
#[tauri::command]
fn logout() {
    *ACCOUNT.lock().unwrap() = None
    ;
    antitamper::clear_launch_grant();
}

#[tauri::command]
fn v3_set_grant(token: String) -> Result<(), String> {
    antitamper::set_launch_grant(token).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn v3_clear_grant() {
    antitamper::clear_launch_grant();
}
#[tauri::command]
fn folder(hope: bool) -> Result<(), String> {
    (|| -> Result<()> {
        let prefs = settings::load(hope)?;
        let path = if !hope && prefs.antitamper {
            let container = antitamper::container_path()?;
            let parent = container.parent().context("ESOV1 容器路径无效")?;
            fs::create_dir_all(parent)?;
            parent.to_path_buf()
        } else {
            prefs.root(hope)?
        };
        Command::new("explorer.exe").arg(path).spawn()?;
        Ok(())
    })()
    .map_err(|e| e.to_string())
}
#[derive(Deserialize)]
struct FileSpec {
    path: String,
    url: String,
    hash: String,
}
impl FileSpec {
    fn valid(&self, bytes: &[u8]) -> bool {
        self.hash
            == match self.hash.len() {
                40 => format!("{:x}", Sha1::digest(bytes)),
                64 => format!("{:x}", Sha256::digest(bytes)),
                128 => format!("{:x}", Sha512::digest(bytes)),
                _ => return false,
            }
    }
    fn ensure(&self, dir: &Path, http: &Client) -> Result<()> {
        let dest = dir.join(&self.path);
        if let Ok(data) = fs::read(&dest) {
            if self.valid(&data) {
                return Ok(());
            }
        }
        let parent = dest.parent().unwrap();
        fs::create_dir_all(parent)?;
        let fetch = || -> Result<()> {
            let bytes = http.get(&self.url).send()?.error_for_status()?.bytes()?;
            ensure!(self.valid(&bytes), "镜像文件校验失败");
            let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
            tmp.write_all(&bytes)?;
            tmp.persist(&dest)?;
            Ok(())
        };
        for n in 1..=3 {
            match fetch() {
                Ok(()) => return Ok(()),
                Err(e) if n == 3 => return Err(e).context(format!("无法下载 {}", self.path)),
                _ => std::thread::sleep(Duration::from_millis(450 * n)),
            }
        }
        unreachable!()
    }
    fn optional(&self) -> bool {
        self.path.starts_with("mods/") || self.path.starts_with("shaderpacks/")
    }
    fn wanted(&self, mods: &HashSet<String>) -> bool {
        !self.optional()
            || self.path == "mods/fabric-api.jar"
            || if self.path.starts_with("shaderpacks/") {
                mods.contains("iris")
            } else {
                mods.contains(&self.path[5..self.path.len() - 4])
            }
    }
}
fn selection(mods: Vec<String>, files: &[FileSpec]) -> Result<HashSet<String>> {
    let mut set = HashSet::new();
    for id in mods {
        ensure!(
            files.iter().any(|f| f.path == format!("mods/{id}.jar")),
            "模组不在白名单内"
        );
        set.insert(id);
    }
    if set.contains("iris") {
        set.insert("sodium".into());
    }
    Ok(set)
}
fn check(dir: &Path, files: &[FileSpec], mods: &HashSet<String>, before: bool) -> Result<()> {
    for folder in ["mods", "shaderpacks", "resourcepacks"] {
        let path = dir.join(folder);
        fs::create_dir_all(&path)?;
        ensure!(!linked(&path)?, "不允许链接目录：{folder}");
        for entry in fs::read_dir(path)? {
            let e = entry?;
            let rel = format!("{folder}/{}", e.file_name().to_string_lossy());
            ensure!(
                e.file_type()?.is_file() && !linked(&e.path())?,
                "不允许目录或链接：{rel}"
            );
            if rel == "shaderpacks/ComplementaryReimagined.zip.txt" {
                continue;
            }
            let f = files
                .iter()
                .find(|f| f.path == rel)
                .with_context(|| format!("发现白名单以外的文件：{rel}，请移出游戏目录"))?;
            ensure!(
                f.valid(&fs::read(e.path())?),
                "文件被修改：{rel}，请移出后重试"
            );
            if !f.wanted(mods) {
                ensure!(before, "发现未选择的文件：{rel}");
                fs::remove_file(e.path())?
            }
        }
    }
    Ok(())
}
fn linked(path: &Path) -> Result<bool> {
    use std::os::windows::fs::MetadataExt;
    Ok(fs::symlink_metadata(path)?.file_attributes() & 0x400 != 0)
}
fn assets(dir: &Path) -> Result<Vec<FileSpec>> {
    let v: Value = serde_json::from_slice(&fs::read(dir.join("assets/indexes/34.json"))?)?;
    let mut hashes = HashSet::new();
    let mut out = vec![];
    for obj in v["objects"].as_object().context("资源索引无效")?.values() {
        let h = obj["hash"].as_str().context("资源哈希缺失")?;
        ensure!(
            h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()),
            "资源哈希无效"
        );
        if hashes.insert(h) {
            let p = format!("{}/{h}", &h[..2]);
            out.push(FileSpec {
                path: format!("assets/objects/{p}"),
                url: format!("https://bmclapi2.bangbang93.com/assets/{p}"),
                hash: h.into(),
            })
        }
    }
    Ok(out)
}
fn install(
    dir: &Path,
    files: &[FileSpec],
    mods: &HashSet<String>,
    threads: usize,
    progress: impl Fn(String) + Sync,
) -> Result<()> {
    check(dir, files, mods, true)?;
    let http = Client::builder()
        .user_agent("PureSurvive/0.1")
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .build()?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .context("无法创建下载线程，请降低线程数后重试")?;
    let batch = |list: Vec<&FileSpec>, label: &str| -> Result<()> {
        let done = Mutex::new(0usize);
        let total = list.len();
        progress(format!("{label} 0%"));
        pool.install(|| {
            list.par_iter().try_for_each(|f| -> Result<()> {
                f.ensure(dir, &http)?;
                let mut completed = done.lock().unwrap();
                *completed += 1;
                let n = *completed;
                if n * 100 / total != (n - 1) * 100 / total {
                    progress(format!("{label} {}%", n * 100 / total))
                }
                Ok(())
            })
        })
    };
    batch(
        files.iter().filter(|f| f.wanted(mods)).collect(),
        "游戏与模组",
    )?;
    batch(assets(dir)?.iter().collect(), "游戏资源")?;
    Ok(())
}
#[tauri::command]
async fn launch(
    app: AppHandle,
    mods: Vec<String>,
    ram: u8,
    threads: usize,
    hope: bool,
    menu: bool,
) -> Result<(), String> {
    worker(move || {
        let _lock = RUN.try_lock().map_err(|_| anyhow!("游戏已启动"))?;
        ensure!((2..=16).contains(&ram), "内存配置错误");
        ensure!((1..=512).contains(&threads),"下载线程数应为 1–512");
        let account = ACCOUNT.lock().unwrap().clone().context("请先登录")?;
        let prefs=settings::load(hope)?;
        if prefs.antitamper { antitamper::ensure_launch_supported(hope)?; }
        // Test stage always uses the signed-read-only v3 path when enabled;
        // the legacy ESOV1_WRITE_KEY overlay prototype is no longer reachable.
        let v3_requested = prefs.antitamper && !hope;
        if v3_requested { ensure!(prefs.java.is_none(), "v3 只读模式不允许自定义 Java，必须使用签名容器内的 Java"); }
        if let Some(java)=&prefs.java {settings::validate_java(java,hope)?;}
        let mut files: Vec<FileSpec> = serde_json::from_str(FILES)?;
        if prefs.java.is_some(){files.retain(|f|f.path!="java.zip");}
        let mods = selection(mods, &files)?;
        let dir = prefs.root(hope)?;
        let progress = |s: String| {
            let _ = app.emit("progress", s);
        };
        if hope {
            use std::{io::{BufRead,BufReader},process::Stdio};
            let tmp=tempfile::tempdir()?;
            let exe=tmp.path().join("hope.exe");
            fs::write(&exe,include_bytes!("../helper/hope.exe"))?;
            let mut command=Command::new(exe);
            command.current_dir(dir).creation_flags(0x08000000)
                .env_remove("JAVA_TOOL_OPTIONS").env_remove("_JAVA_OPTIONS").env_remove("JDK_JAVA_OPTIONS")
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
            antitamper::strip_private_env(&mut command);
            let mut child=command.spawn()?;
            writeln!(child.stdin.take().unwrap(),"{}",json!({"username":account.name,"uuid":account.id,"token":account.token,"ram":ram,"threads":threads,"auth":AUTH,"java":prefs.java}))?;
            let mut error=String::from("整合包启动失败，请查看 hope.log");
            for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok){
                if line.starts_with("错误："){error=line}else if line.len()<70 {progress(line)}
            }
            ensure!(child.wait()?.success(),"{error}");
            return Ok(());
        }
        let mut protection = if prefs.antitamper {
            Some(if v3_requested { antitamper::begin_readonly()? } else { antitamper::begin(hope)? })
        } else {
            None
        };
        let read_only = protection.as_ref().map(|p| p.read_only()).unwrap_or(false);
        let writable_dir = dir;
        let dir = protection.as_ref().map(|p| p.game_dir().to_path_buf()).unwrap_or_else(|| writable_dir.clone());
        let _v3_layout = if read_only {
            Some(v3_game::prepare(&dir, &writable_dir, protection.as_ref().unwrap().protected_roots())?)
        } else {
            None
        };
        if read_only {
            progress("v3 只读镜像校验通过".into());
            protection.as_ref().unwrap().verify_release(&dir)?;
        } else {
            install(&dir, &files, &mods, threads, progress)?;
        }
        progress("启动前校验".into());
        if !read_only {
            if let Some(protection) = protection.as_ref() {
            // install() has just downloaded/replaced client.jar, libraries, mods
            // and runtime files from mirrors. Verify the exact protected set
            // against the server-signed manifest again before the JVM starts.
            protection.verify_release(&dir)?;
            }
        }
        let runtime_base = if read_only { &writable_dir } else { &dir };
        let runtime = tempfile::tempdir_in(runtime_base)?;
        let executable=if let Some(path)=prefs.java {path} else {
        let java = fs::read(dir.join("java.zip"))?;
        ensure!(
            files.iter().any(|f| f.path == "java.zip" && f.valid(&java)),
            "Java 校验失败"
        );
        zip::ZipArchive::new(std::io::Cursor::new(java))?.extract(runtime.path())?;
        runtime.path().join("jdk-25.0.5.1+2-jre/bin/javaw.exe")
        };
        let mut cp = vec![];
        for f in files
            .iter()
            .filter(|f| f.wanted(&mods) && f.path != "java.zip")
        {
            let p = dir.join(&f.path);
            ensure!(f.valid(&fs::read(&p)?), "启动前校验失败：{}", f.path);
            if f.path.starts_with("libs/") {
                cp.push(p)
            }
        }
        check(&dir, &files, &mods, false)?;
        let mut cmd = Command::new(executable);
        cmd.current_dir(if read_only { &writable_dir } else { &dir }).creation_flags(0x08000000);
        for k in [
            "JAVA_TOOL_OPTIONS",
            "_JAVA_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "CLASSPATH",
        ] {
            cmd.env_remove(k);
        }
        antitamper::strip_private_env(&mut cmd);
        let javaagent = if read_only {
            format!("-javaagent:{}={AUTH}", dir.join("agent.jar").display())
        } else {
            format!("-javaagent:agent.jar={AUTH}")
        };
        let assets_dir = if read_only {
            dir.join("assets").to_string_lossy().into_owned()
        } else {
            "assets".into()
        };
        cmd.arg(format!("-Xmx{ram}G"))
            .arg(javaagent)
            .args([
                "-XX:+DisableAttachMechanism",
                "-XX:StackShadowPages=32",
                "--enable-native-access=ALL-UNNAMED",
                "--add-exports",
                "java.base/jdk.internal.misc=ALL-UNNAMED",
                "-DFabricMcEmu= net.minecraft.client.main.Main ",
                "-Dminecraft.launcher.brand=PureSurvive",
                concat!("-Dminecraft.launcher.version=",env!("CARGO_PKG_VERSION")),
                "-cp",
            ])
            .arg(std::env::join_paths(cp)?)
            .args([
                "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "--username",
                &account.name,
                "--uuid",
                &account.id,
                "--accessToken",
                &account.token,
                "--version",
                "26.3",
                "--versionType",
                "release",
                "--gameDir",
                ".",
                "--assetsDir",
                &assets_dir,
                "--assetIndex",
                "34",
            ]);
        if !menu {cmd.args(["--quickPlayMultiplayer",SERVER]);}
        let mut game = cmd.spawn().context("Java 启动失败")?;
        if let Some(protection) = protection.as_mut() {
            if let Err(error) = protection.approve_client(game.id()) {
                let _ = game.kill();
                let _ = game.wait();
                return Err(error);
            }
        }
        progress("游戏运行中".into());
        let status = match game.wait() {
            Ok(status) => status,
            Err(error) => {
                let _ = game.kill();
                let _ = game.wait();
                return Err(error.into());
            }
        };
        if let Some(protection) = protection.as_mut() {
            protection.finish(status.success())?;
        }
        if !status.success() {
            bail!("游戏异常退出（{status}），请在设置中打开游戏目录，查看 logs/latest.log。")
        };
        Ok(())
    })
    .await
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
                login,
                logout,
                folder,
                v3_set_grant,
                v3_clear_grant,
                launch,
            settings::preferences,
            settings::register,
            updater::launcher_update,
            peer::signal,
            peer::lan_worlds,
            peer::bridge,
            peer::disconnect,
            peer::packet
        ])
        .run(tauri::generate_context!())
        .expect("Tauri 启动失败")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whitelist() {
        let files: Vec<FileSpec> = serde_json::from_str(FILES).unwrap();
        assert!(files.iter().all(|f| matches!(f.hash.len(), 40 | 64 | 128)));
        let dir = tempfile::tempdir().unwrap();
        let mods = selection(vec!["iris".into()], &files).unwrap();
        assert!(mods.contains("sodium"));
        assert!(selection(vec!["other".into()], &files).is_err());
        check(dir.path(), &files, &mods, true).unwrap();
        for name in ["extra.jar", "iris.jar"] {
            let p = dir.path().join("mods").join(name);
            fs::write(&p, b"invalid").unwrap();
            assert!(check(dir.path(), &files, &mods, true).is_err());
            fs::remove_file(p).unwrap();
        }
    }
    #[test]
    #[ignore]
    fn mirrors() {
        let files: Vec<FileSpec> = serde_json::from_str(FILES).unwrap();
        let dir = std::env::temp_dir().join("ps-mirror-test-263");
        let mods = selection(vec!["iris".into()], &files).unwrap();
        let http = Client::builder()
            .user_agent("PureSurvive/0.1")
            .https_only(true)
            .timeout(Duration::from_secs(180))
            .build()
            .unwrap();
        for f in files.iter().filter(|f| f.wanted(&mods)) {
            f.ensure(&dir, &http).unwrap()
        }
        let list = assets(&dir).unwrap();
        assert!(list.len() > 4000);
        for f in list.iter().step_by(1000) {
            f.ensure(&dir, &http).unwrap()
        }
        check(&dir, &files, &mods, false).unwrap();
    }
}
