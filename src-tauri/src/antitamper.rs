//! Optional ESOV1 2.0 anti-tamper guard bridge for PureSurvive.
//!
//! The write key is read only from `ESOV1_WRITE_KEY`; it is never serialized,
//! logged, or passed to Minecraft.  The Guard host receives a fresh random
//! per-launch API key in a cleared/minimal environment.

use crate::storage;
use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::Engine;
use hmac::{Hmac, Mac};
use reqwest::blocking::Client;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type HmacSha256 = Hmac<Sha256>;

const GUARD_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const READY_TIMEOUT: Duration = Duration::from_secs(30);
const HOST_STOP_TIMEOUT: Duration = Duration::from_secs(12);
const V3_RELEASE_URL: &str = "https://Duanruian.dpdns.org:65535";

/// Test-stage launch grant kept only in process memory. It is never written to
/// settings/localStorage/logs and is zeroized on replacement/clear.
static LAUNCH_GRANT: Mutex<Option<zeroize::Zeroizing<String>>> = Mutex::new(None);

pub fn set_launch_grant(token: String) -> Result<()> {
    let token = token.trim().to_string();
    ensure!(token.len() >= 32, "领取令牌长度不足");
    ensure!(token.is_ascii(), "领取令牌格式无效");
    let mut grant = LAUNCH_GRANT
        .lock()
        .map_err(|_| anyhow!("领取令牌内存锁异常"))?;
    *grant = Some(zeroize::Zeroizing::new(token));
    Ok(())
}

pub fn clear_launch_grant() {
    if let Ok(mut grant) = LAUNCH_GRANT.lock() {
        *grant = None;
    }
}

fn launch_grant() -> Result<String> {
    if let Ok(grant) = LAUNCH_GRANT.lock() {
        if let Some(token) = grant.as_ref() {
            return Ok(token.as_str().to_string());
        }
    }
    env::var("ESOV1_LAUNCHER_TOKEN")
        .ok()
        .filter(|value| !value.is_empty())
        .context("尚未在本会话保存 ESOV1 领取令牌，请登录/在设置中填写测试领取令牌")
}

const GUARD_ENV_ALLOWLIST: &[&str] = &[
    "SystemRoot",
    "windir",
    "SystemDrive",
    "ComSpec",
    "PATH",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "CommonProgramFiles",
    "CommonProgramFiles(x86)",
    "ALLUSERSPROFILE",
    "PUBLIC",
    "HOMEDRIVE",
    "HOMEPATH",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "OS",
    "COMPUTERNAME",
    "USERNAME",
    "USERDOMAIN",
    "SESSIONNAME",
    "DOTNET_ROOT",
    "DOTNET_ROOT_X64",
];

/// An unlocked, mounted Guard session. Dropping it without a successful
/// `finish` discards the overlay and shuts the host down best-effort.
pub struct Protection {
    guard: GuardClient,
    child: Option<Child>,
    mount_path: PathBuf,
    release_manifest: crate::release::ReleaseManifest,
    read_only: bool,
    mounted: bool,
    client_approved: bool,
    finished: bool,
}

impl Protection {
    pub fn game_dir(&self) -> &Path {
        &self.mount_path
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    pub fn protected_roots(&self) -> &[String] {
        self.release_manifest.protected_roots()
    }

    /// Re-check the server-signed protected paths after all mirror downloads and
    /// installs, immediately before the JVM is allowed to start. Verification
    /// before mounting is not sufficient because install() may replace files.
    pub fn verify_release(&self, dir: &Path) -> Result<()> {
        self.release_manifest
            .verify_mount(dir)
            .context("下载完成后服务器签名发布校验失败，拒绝启动 Minecraft 客户端")
    }

    pub fn approve_client(&mut self, pid: u32) -> Result<()> {
        if self.read_only {
            self.client_approved = true;
            return Ok(());
        }
        self.guard
            .allow_client(pid)
            .context("ESOV1 2.0 反修改拒绝登记游戏进程")?;
        self.client_approved = true;
        Ok(())
    }

    /// Commit the overlay only for a successfully exited, previously approved
    /// client. Any other exit path discards changes. Cleanup is always attempted
    /// even if unmount fails.
    pub fn finish(&mut self, want_save: bool) -> Result<()> {
        if self.finished {
            return Ok(());
        }
        let mut first_error: Option<anyhow::Error> = None;
        if self.mounted {
            let save = want_save && self.client_approved;
            if let Err(error) = self.guard.unmount(save) {
                first_error = Some(error);
            }
            self.mounted = false;
        }
        if let Err(error) = self.stop_host() {
            if first_error.is_none() {
                first_error = Some(error);
            }
        }
        self.finished = true;
        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn stop_host(&mut self) -> Result<()> {
        let Some(mut child) = self.child.take() else {
            return Ok(());
        };
        // Shutdown may close the socket before replying; it is best-effort.
        let _ = self.guard.shutdown();
        let deadline = Instant::now() + HOST_STOP_TIMEOUT;
        loop {
            if let Some(status) = child.try_wait().context("无法查询 ESOV1 Guard 宿主状态")?
            {
                if status.success() {
                    return Ok(());
                }
                bail!("ESOV1 Guard 宿主的退出状态异常（{status}）");
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                bail!("ESOV1 Guard 宿主未在限定时间内退出，已强制终止");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Protection {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self.finish(false);
        }
    }
}

/// Start the bundled Guard host, unlock the container with `ESOV1_WRITE_KEY`,
/// and mount a write overlay. The returned session owns the mount until
/// `finish` (or Drop) unmounts it.
pub fn begin(hope: bool) -> Result<Protection> {
    ensure_launch_supported(hope)?;
    let source = resolve_guard_source()?;
    let runtime = runtime_cache()?.join(runtime_id(&source)?);
    sync_runtime(&source, &runtime)?;
    let container = container_path()?;
    if !container.is_file() {
        bail!(
            "找不到 ESOV1 2.0 容器：{}。请先把 PureSurvive 游戏目录打包为 .eso 容器并放到该位置，或设置 ESOV1_CONTAINER_PATH。",
            container.display()
        );
    }
    // The server signature is the write-authority root. It is checked before
    // any decryption/write key is used, and again over protected plaintext
    // after mounting. There is deliberately no unsigned fallback.
    let manifest = crate::release::load_and_verify(
        &crate::release::manifest_path()?,
        crate::release::unix_now()?,
    )?;
    manifest.verify_container(&container)?;
    let sequence_path = crate::release::state_path()?;
    crate::release::check_sequence(&manifest, &sequence_path)?;
    let mount_path = mount_path()?;
    if let Some(parent) = mount_path.parent() {
        fs::create_dir_all(parent).context("无法创建 ESOV1 挂载点的父目录")?;
    }
    let write_key = env::var("ESOV1_WRITE_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .context("已启用 ESOV1 2.0 反修改，但未设置 ESOV1_WRITE_KEY 环境变量")?;

    let api_key = random_api_key();
    let mut child = spawn_guard(&runtime, &container, &api_key)?;
    let setup = (|| -> Result<Protection> {
        let ready = wait_ready(&runtime, &mut child, &api_key, &container)?;
        let mut guard = GuardClient::new(ready.port, &api_key)?;
        guard.unlock(&write_key).context("ESOV1 2.0 容器解锁失败")?;
        let mounted = guard
            .mount(&mount_path)
            .context("ESOV1 2.0 反修改挂载失败")?;
        let post_mount = (|| -> Result<()> {
            manifest.verify_mount(Path::new(&mounted))?;
            crate::release::commit_sequence(&manifest, &sequence_path)?;
            Ok(())
        })();
        if let Err(error) = post_mount {
            let _ = guard.unmount(false);
            let _ = guard.shutdown();
            return Err(error.context("服务器签名的受保护模组/路径校验失败，拒绝启动"));
        }
        Ok(Protection {
            guard,
            child: None,
            mount_path: PathBuf::from(mounted),
            release_manifest: manifest,
            read_only: false,
            mounted: true,
            client_approved: false,
            finished: false,
        })
    })();
    match setup {
        Ok(mut protection) => {
            protection.child = Some(child);
            Ok(protection)
        }
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error)
        }
    }
}

/// v3 launcher entry: authenticate to the signer with this session's launcher
/// token, receive the latest signed release + short-lived read credential, and
/// mount it read-only. No write key is read from the environment or delivered
/// to the Guard. The returned session never has a save path.
pub fn begin_readonly() -> Result<Protection> {
    ensure_launch_supported(false)?;
    let base = env::var("ESOV1_RELEASE_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| V3_RELEASE_URL.to_string());
    let token = launch_grant().ok();
    let lease = crate::release_access::fetch_current_release(
        &base,
        token.as_deref(),
        crate::release::unix_now()?,
    )?;
    let manifest = lease.manifest().clone();
    ensure!(
        manifest
            .protected_roots()
            .iter()
            .any(|root| root == "mods" || root.starts_with("mods/")),
        "v3 服务器签名清单没有把 mods 目录列为受保护路径，拒绝启动"
    );
    let source = resolve_guard_source()?;
    let runtime = runtime_cache()?.join(runtime_id(&source)?);
    sync_runtime(&source, &runtime)?;
    let container = container_path()?;
    if !container.is_file() {
        bail!("找不到服务器签名的 ESOV1 v3 容器：{}", container.display());
    }
    manifest.verify_container(&container)?;
    let sequence_path = crate::release::state_path()?;
    crate::release::check_sequence(&manifest, &sequence_path)?;
    let mount_path = mount_path()?;
    if let Some(parent) = mount_path.parent() {
        fs::create_dir_all(parent).context("无法创建 v3 只读挂载点的父目录")?;
    }
    let api_key = random_api_key();
    let mut child = spawn_guard(&runtime, &container, &api_key)?;
    let setup = (|| -> Result<Protection> {
        let ready = wait_ready(&runtime, &mut child, &api_key, &container)?;
        let mut guard = GuardClient::new(ready.port, &api_key)?;
        let credential = zeroize::Zeroizing::new(
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(lease.content_key()),
        );
        guard
            .unlock_read_only(&credential)
            .context("ESOV1 v3 只读凭据解锁失败")?;
        drop(credential);
        drop(lease);
        let mounted = guard
            .mount_read_only(&mount_path)
            .context("ESOV1 v3 只读挂载失败")?;
        let post_mount = (|| -> Result<()> {
            manifest.verify_mount(Path::new(&mounted))?;
            crate::release::commit_sequence(&manifest, &sequence_path)?;
            Ok(())
        })();
        if let Err(error) = post_mount {
            let _ = guard.unmount(false);
            let _ = guard.shutdown();
            return Err(error.context("v3 下载前服务器签名的受保护路径校验失败"));
        }
        Ok(Protection {
            guard,
            child: None,
            mount_path: PathBuf::from(mounted),
            release_manifest: manifest,
            read_only: true,
            mounted: true,
            client_approved: false,
            finished: false,
        })
    })();
    match setup {
        Ok(mut protection) => {
            protection.child = Some(child);
            Ok(protection)
        }
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(error)
        }
    }
}

pub fn ensure_launch_supported(hope: bool) -> Result<()> {
    if hope {
        bail!(
            "ESOV1 2.0 反修改当前仅支持 PureSurvive（Fabric）直接启动；Hope and Despair 由 Python 助手间接启动，尚未接入。
            请在 Hope and Despair 设置中关闭反修改，或切换到 PureSurvive。"
        );
    }
    Ok(())
}

/// The container path can be overridden with `ESOV1_CONTAINER_PATH`.
pub fn container_path() -> Result<PathBuf> {
    if let Some(value) = env::var_os("ESOV1_CONTAINER_PATH").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            bail!("ESOV1_CONTAINER_PATH 必须是绝对路径");
        }
        return Ok(path);
    }
    Ok(storage::eso_dir()?.join("containers").join("pure.eso"))
}

fn mount_path() -> Result<PathBuf> {
    let path =
        if let Some(value) = env::var_os("ESOV1_MOUNT_PATH").filter(|value| !value.is_empty()) {
            PathBuf::from(value)
        } else {
            storage::eso_dir()?.join("mounts").join("pure")
        };
    if !path.is_absolute() {
        bail!("ESOV1_MOUNT_PATH 必须是绝对路径");
    }
    Ok(path)
}

fn runtime_cache() -> Result<PathBuf> {
    Ok(storage::eso_dir()?.join("runtime"))
}

/// Locate the vendored Guard runtime without embedding a developer path.
fn resolve_guard_source() -> Result<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(value) = env::var_os("ESOV1_GUARD_DIR").filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(value));
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("esov1").join("guard"));
            candidates.push(dir.join("resources").join("esov1").join("guard"));
            // cargo run/test: <repo>/src-tauri/target/{debug,release}/puresurvive.exe
            if let Some(src_tauri) = dir.parent().and_then(Path::parent) {
                candidates.push(src_tauri.join("esov1-guard"));
            }
        }
    }
    for candidate in &candidates {
        if candidate.join("Eso.Studio.exe").is_file() {
            return Ok(candidate.clone());
        }
    }
    let _ = candidates;
    bail!(
        "找不到 ESOV1 2.0 Guard 运行时（Eso.Studio.exe）。请使用包含 esov1/guard 的发行包，或设置 ESOV1_GUARD_DIR 指向运行时目录。"
    )
}

fn is_runtime_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|value| value.to_str())
            .map(|value| value.to_ascii_lowercase())
            .as_deref(),
        Some("exe" | "dll" | "json" | "tsv")
    )
}

fn collect_runtime_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, PathBuf)>) -> Result<()> {
    for entry in fs::read_dir(dir)
        .with_context(|| format!("无法读取 ESOV1 运行时目录：{}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            // Never copy runtime state/logs from a user-supplied Guard directory.
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if matches!(name.as_ref(), "data" | "logs") {
                continue;
            }
            collect_runtime_files(root, &path, out)?;
        } else if path.is_file() && is_runtime_file(&path) {
            out.push((path.strip_prefix(root)?.to_path_buf(), path));
        }
    }
    Ok(())
}

fn runtime_fingerprint(files: &[(PathBuf, PathBuf)]) -> Result<String> {
    let mut digest = Sha256::new();
    for (relative, source) in files {
        digest.update(relative.to_string_lossy().as_bytes());
        digest.update([0]);
        digest.update(fs::read(source)?);
        digest.update([0]);
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn runtime_id(source: &Path) -> Result<String> {
    let mut files = Vec::new();
    collect_runtime_files(source, source, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let fingerprint = runtime_fingerprint(&files)?;
    Ok(format!("guard-{}", &fingerprint[..16]))
}

/// Copy only the Guard's runtime files into a writable per-user cache. The
/// content fingerprint makes upgrades replace the cached host atomically per
/// launch and excludes any logs/data/session files from a user-supplied source.
pub fn sync_runtime(source: &Path, cache: &Path) -> Result<()> {
    if !source.join("Eso.Studio.exe").is_file() {
        bail!("ESOV1 Guard 运行时缺少 Eso.Studio.exe");
    }
    let mut files = Vec::new();
    collect_runtime_files(source, source, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let fingerprint = runtime_fingerprint(&files)?;
    let marker = cache.join(".esov1-runtime.sha256");
    if fs::read_to_string(&marker).ok().as_deref() == Some(fingerprint.as_str())
        && cache.join("Eso.Studio.exe").is_file()
    {
        return Ok(());
    }
    if cache.exists() {
        fs::remove_dir_all(cache).context("无法清理旧的 ESOV1 运行时缓存")?;
    }
    fs::create_dir_all(cache).context("无法创建 ESOV1 运行时缓存")?;
    for (relative, source_path) in &files {
        let destination = cache.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source_path, destination)
            .with_context(|| format!("无法复制 ESOV1 运行文件：{}", relative.display()))?;
    }
    fs::write(marker, fingerprint)?;
    Ok(())
}

fn random_api_key() -> String {
    let mut bytes = [0u8; 32];
    rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut bytes);
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Game/helper child processes must never inherit ESOV1 configuration or the
/// write secret. This complements the existing Java option scrubbing.
pub fn strip_private_env(command: &mut Command) {
    for (name, _) in env::vars_os() {
        let text = name.to_string_lossy();
        let upper = text.to_ascii_uppercase();
        if upper.starts_with("ESOV1_") || upper == "ESO_API_KEY" || upper == "ESO_WRITE_KEY" {
            command.env_remove(name);
        }
    }
}

fn spawn_guard(runtime: &Path, container: &Path, api_key: &str) -> Result<Child> {
    ensure_ascii_runtime(runtime)?;
    let mut command = Command::new(runtime.join("Eso.Studio.exe"));
    command
        .current_dir(runtime)
        .arg("--guard-api")
        .arg(container)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_clear()
        .creation_flags(0x08000000); // CREATE_NO_WINDOW
    for name in GUARD_ENV_ALLOWLIST {
        if let Some(value) = env::var_os(name).filter(|value| !value.is_empty()) {
            command.env(name, value);
        }
    }
    // The .NET Host creates an RSA key in the Windows user key store for its
    // SChannel TLS certificate. With a fully cleared environment SChannel
    // cannot find that store (0x8009030D). Give Guard its own writable profile
    // under the portable data directory instead of exposing the user's real
    // APPDATA/LOCALAPPDATA.
    let profile = storage::data_root()?.join("guard-profile");
    let roaming = profile.join("AppData").join("Roaming");
    let local = profile.join("AppData").join("Local");
    let temp = profile.join("Temp");
    for directory in [&roaming, &local, &temp] {
        fs::create_dir_all(directory).context("无法创建 Guard 受控用户配置目录")?;
    }
    command
        .env("USERPROFILE", &profile)
        .env("APPDATA", &roaming)
        .env("LOCALAPPDATA", &local)
        .env("TEMP", &temp)
        .env("TMP", &temp);
    command.env("ESO_API_KEY", api_key);
    command.spawn().context(
        "无法启动 ESOV1 2.0 Guard 宿主（需要 Windows x64 与 WinFsp；.NET 运行时已随安装包内置）",
    )
}

/// The ESOV1 Host's single-file/SChannel bootstrap currently fails when its
/// runtime root contains non-ASCII characters (observed 0x8009030D). Fail with
/// an actionable message before spawning instead of leaving a TLS error.
fn ensure_ascii_runtime(runtime: &Path) -> Result<()> {
    if !runtime.to_string_lossy().is_ascii() {
        bail!(
            "ESOV1 Guard 运行时路径包含非 ASCII 字符（当前 v3 Host 限制）：{}。请把 PureSurvive 安装到纯英文路径后重试。",
            runtime.display()
        );
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReadyInfo {
    port: u16,
    pid: u32,
    container: String,
    proof: String,
}

fn wait_ready(
    runtime: &Path,
    child: &mut Child,
    api_key: &str,
    container: &Path,
) -> Result<ReadyInfo> {
    let ready_file = runtime.join("data").join("guard-api.json");
    let deadline = Instant::now() + READY_TIMEOUT;
    let expected_pid = child.id();
    let mut last_reason = "尚未写出就绪文件".to_string();
    loop {
        if let Some(status) = child.try_wait().context("无法查询 Guard 宿主状态")? {
            bail!("ESOV1 2.0 Guard 宿主提前退出（{status}）：{last_reason}");
        }
        if ready_file.is_file() {
            match fs::read_to_string(&ready_file)
                .ok()
                .and_then(|text| serde_json::from_str::<ReadyInfo>(&text).ok())
            {
                Some(info) => match verify_ready(&info, api_key, expected_pid, container) {
                    Ok(()) => return Ok(info),
                    Err(reason) => last_reason = reason,
                },
                None => last_reason = "就绪文件正在写入或内容无效".to_string(),
            }
        }
        if Instant::now() >= deadline {
            bail!("等待 ESOV1 2.0 Guard 宿主就绪超时：{last_reason}");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn compute_proof(api_key: &str, port: u16, pid: u32) -> String {
    let mut mac =
        HmacSha256::new_from_slice(api_key.as_bytes()).expect("HMAC accepts keys of any size");
    mac.update(format!("eso-guard-api|{port}|{pid}").as_bytes());
    format!("{:x}", mac.finalize().into_bytes())
}

fn verify_ready(
    info: &ReadyInfo,
    api_key: &str,
    pid: u32,
    container: &Path,
) -> std::result::Result<(), String> {
    if info.pid != pid {
        return Err("就绪文件 PID 与本次宿主不匹配".into());
    }
    if info.port == 0 {
        return Err("就绪文件端口无效".into());
    }
    let expected = fs::canonicalize(container).map_err(|_| "无法解析容器路径".to_string())?;
    let actual =
        fs::canonicalize(&info.container).map_err(|_| "就绪文件容器路径无效".to_string())?;
    if expected.to_string_lossy().to_ascii_lowercase()
        != actual.to_string_lossy().to_ascii_lowercase()
    {
        return Err("就绪文件容器路径与本次容器不匹配".into());
    }
    let expected_proof = compute_proof(api_key, info.port, info.pid);
    if info.proof.trim().to_ascii_lowercase() != expected_proof {
        return Err("就绪文件 HMAC 证明校验失败".into());
    }
    Ok(())
}

struct GuardClient {
    http: Client,
    base_url: String,
    api_key: String,
    session: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UnlockResult {
    token: String,
    writable: bool,
}

impl GuardClient {
    fn new(port: u16, api_key: &str) -> Result<Self> {
        let http = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .build()
            .context("无法创建 ESOV1 Guard HTTP 客户端")?;
        Ok(Self {
            http,
            base_url: format!("http://127.0.0.1:{port}"),
            api_key: api_key.to_string(),
            session: None,
        })
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
        include_session: bool,
        timeout: Option<Duration>,
    ) -> Result<String> {
        let mut request = self
            .http
            .request(method, format!("{}/{path}", self.base_url))
            .header("X-ESO-Api-Key", &self.api_key);
        if include_session {
            if let Some(session) = &self.session {
                request = request.header("X-ESO-Session", session);
            }
        }
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().context("无法连接 ESOV1 Guard")?;
        let status = response.status();
        let text = response.text().unwrap_or_default();
        if !status.is_success() {
            let summary: String = text.trim().chars().take(500).collect();
            bail!("ESOV1 Guard 请求 {path} 失败（{status}）：{summary}");
        }
        Ok(text)
    }

    fn submit_unlock(&mut self, key: &str) -> Result<UnlockResult> {
        let text = self.request(
            reqwest::Method::POST,
            "v1/session/unlock",
            Some(&json!({ "key": key })),
            false,
            Some(GUARD_REQUEST_TIMEOUT),
        )?;
        let result: UnlockResult =
            serde_json::from_str(&text).context("ESOV1 Guard 解锁响应无效")?;
        if result.token.is_empty() {
            bail!("ESOV1 Guard 解锁响应缺少会话令牌");
        }
        self.session = Some(result.token.clone());
        Ok(result)
    }

    fn unlock(&mut self, write_key: &str) -> Result<()> {
        let result = self.submit_unlock(write_key)?;
        if !result.writable {
            bail!("ESOV1 容器密钥不是写入等级，无法启用反修改挂载");
        }
        Ok(())
    }

    /// v3: submit only the server-delivered read/recovery credential. A write
    /// grade response is rejected so the launcher never obtains save authority.
    #[allow(dead_code)]
    fn unlock_read_only(&mut self, read_key: &str) -> Result<()> {
        let result = self.submit_unlock(read_key)?;
        if result.writable {
            bail!("v3 只读会话拒绝写入等级凭据");
        }
        Ok(())
    }

    fn mount(&self, mount_path: &Path) -> Result<String> {
        let text = self.request(
            reqwest::Method::POST,
            "v1/mount",
            Some(&json!({
                "mountPath": mount_path.to_string_lossy(),
                "clientPids": [],
                "allowAnyClientImage": false
            })),
            true,
            Some(GUARD_REQUEST_TIMEOUT),
        )?;
        let value: Value = serde_json::from_str(&text).context("ESOV1 Guard 挂载响应无效")?;
        let mounted = value["mountPath"]
            .as_str()
            .filter(|value| !value.is_empty())
            .context("ESOV1 Guard 挂载响应缺少 mountPath")?;
        Ok(mounted.to_string())
    }

    /// v3 immutable mount. The Guard endpoint refuses Write roles and has no
    /// overlay/allow-client/write-back path.
    #[allow(dead_code)]
    fn mount_read_only(&self, mount_path: &Path) -> Result<String> {
        let text = self.request(
            reqwest::Method::POST,
            "v1/mount-readonly",
            Some(&json!({ "mountPath": mount_path.to_string_lossy() })),
            true,
            Some(GUARD_REQUEST_TIMEOUT),
        )?;
        let value: Value = serde_json::from_str(&text).context("ESOV1 Guard 只读挂载响应无效")?;
        if value["readOnly"] != true {
            bail!("ESOV1 Guard 没有确认只读挂载");
        }
        let mounted = value["mountPath"]
            .as_str()
            .filter(|value| !value.is_empty())
            .context("ESOV1 Guard 只读挂载响应缺少 mountPath")?;
        Ok(mounted.to_string())
    }

    fn allow_client(&self, pid: u32) -> Result<()> {
        self.request(
            reqwest::Method::POST,
            "v1/guard/allow-client",
            Some(&json!({ "pid": pid })),
            true,
            Some(GUARD_REQUEST_TIMEOUT),
        )?;
        Ok(())
    }

    fn unmount(&self, save: bool) -> Result<()> {
        // Deliberately no overall timeout: large write-backs are owned by the
        // Guard host and must not be interrupted by a launcher-side timer.
        self.request(
            reqwest::Method::POST,
            "v1/unmount",
            Some(&json!({ "save": save })),
            true,
            None,
        )?;
        Ok(())
    }

    fn shutdown(&self) -> Result<()> {
        let _ = self.request(
            reqwest::Method::POST,
            "v1/shutdown",
            Some(&json!({})),
            true,
            Some(Duration::from_secs(15)),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_for(api_key: &str, port: u16, pid: u32, container: &Path) -> ReadyInfo {
        ReadyInfo {
            port,
            pid,
            container: container.to_string_lossy().into_owned(),
            proof: compute_proof(api_key, port, pid),
        }
    }

    #[test]
    fn guard_ready_proof_is_bound_to_key_pid_port_and_container() {
        let temp = tempfile::tempdir().unwrap();
        let container = temp.path().join("pack.eso");
        fs::write(&container, b"fixture").unwrap();
        let ready = ready_for("fresh-api-key", 45800, 1234, &container);
        assert!(verify_ready(&ready, "fresh-api-key", 1234, &container).is_ok());
        assert!(verify_ready(&ready, "another-key", 1234, &container).is_err());
        assert!(verify_ready(&ready, "fresh-api-key", 9999, &container).is_err());
        assert!(compute_proof("fresh-api-key", 45801, 1234) != ready.proof);
    }

    #[test]
    fn runtime_cache_strips_state_and_debug_files_and_tracks_content() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let cache = temp.path().join("cache");
        fs::create_dir_all(source.join("logs")).unwrap();
        fs::create_dir_all(source.join("data")).unwrap();
        fs::create_dir_all(source.join("runtimes/win-x64/native")).unwrap();
        fs::write(source.join("Eso.Studio.exe"), b"host-one").unwrap();
        fs::write(source.join("Eso.Core.dll"), b"core").unwrap();
        fs::write(source.join("Eso.Studio.runtimeconfig.json"), b"{}").unwrap();
        fs::write(
            source.join("runtimes/win-x64/native/WebView2Loader.dll"),
            b"loader",
        )
        .unwrap();
        fs::write(source.join("logs/guard-api.log"), b"must-not-copy").unwrap();
        fs::write(source.join("data/guard-api.json"), b"stale-ready").unwrap();
        fs::write(source.join("Eso.Studio.pdb"), b"debug").unwrap();
        sync_runtime(&source, &cache).unwrap();
        assert_eq!(fs::read(cache.join("Eso.Studio.exe")).unwrap(), b"host-one");
        assert!(!cache.join("logs").exists());
        assert!(!cache.join("data/guard-api.json").exists());
        assert!(!cache.join("Eso.Studio.pdb").exists());
        let marker = fs::read_to_string(cache.join(".esov1-runtime.sha256")).unwrap();
        sync_runtime(&source, &cache).unwrap();
        assert_eq!(
            fs::read_to_string(cache.join(".esov1-runtime.sha256")).unwrap(),
            marker
        );
        fs::write(source.join("Eso.Studio.exe"), b"host-two").unwrap();
        sync_runtime(&source, &cache).unwrap();
        assert_eq!(fs::read(cache.join("Eso.Studio.exe")).unwrap(), b"host-two");
        assert_ne!(
            fs::read_to_string(cache.join(".esov1-runtime.sha256")).unwrap(),
            marker
        );
    }

    #[test]
    fn hope_pack_is_explicitly_rejected_by_protected_launcher() {
        assert!(ensure_launch_supported(false).is_ok());
        let error = ensure_launch_supported(true).unwrap_err().to_string();
        assert!(error.contains("Hope and Despair"));
        assert!(error.contains("仅支持 PureSurvive"));
    }

    #[test]
    fn game_child_cannot_inherit_esov1_secrets() {
        let marker = format!("esov1-secret-{}", std::process::id());
        let api_marker = format!("guard-api-{}", std::process::id());
        let old_api = env::var_os("ESO_API_KEY");
        env::set_var("ESOV1_RUST_TEST_SECRET", &marker);
        env::set_var("ESO_API_KEY", &api_marker);
        let mut command = Command::new("cmd.exe");
        command
            .args(["/d", "/c", "set"])
            .env("PS_SAFE_MARKER", "visible");
        strip_private_env(&mut command);
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("PS_SAFE_MARKER=visible"));
        assert!(!stdout.contains(&marker));
        assert!(!stdout.contains(&api_marker));
        env::remove_var("ESOV1_RUST_TEST_SECRET");
        match old_api {
            Some(value) => env::set_var("ESO_API_KEY", value),
            None => env::remove_var("ESO_API_KEY"),
        }
    }

    /// Live-only v3 smoke. Set ESOV1_RELEASE_URL (HTTPS or loopback tunnel),
    /// ESOV1_LAUNCHER_TOKEN, ESOV1_CONTAINER_PATH, ESOV1_MOUNT_PATH and
    /// ESOV1_GUARD_DIR to the patched self-contained Guard runtime. The token
    /// and CK are read from the environment and never printed by this test.
    #[test]
    #[ignore]
    fn live_v3_readonly_begin() {
        let mut protection = begin_readonly().expect("v3 begin_readonly");
        assert!(protection.read_only());
        assert!(protection.protected_roots().iter().any(|r| r == "mods"));
        let game = protection.game_dir();
        let dummy = fs::read(game.join("mods/dummy.jar")).expect("approved mod readable");
        assert_eq!(dummy, b"PURESURVIVE-V3-E2E-ONLY-NOT-A-REAL-MOD");
        assert!(fs::write(game.join("mods/new-cheat.jar"), b"x").is_err());
        protection
            .approve_client(999_999)
            .expect("read-only approval is a no-op");
        protection.finish(false).expect("unmount read-only");
    }

    #[test]
    fn guard_runtime_path_must_be_ascii_for_v3_host() {
        assert!(
            ensure_ascii_runtime(Path::new(r"D:\PureSurvive\data\eso\runtime\guard-123")).is_ok()
        );
        let error = ensure_ascii_runtime(Path::new("D:\\游戏\\data\\eso\\runtime\\guard-123"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("非 ASCII"));
    }
}
