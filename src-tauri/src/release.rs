//! Server-signed immutable release verification.
//!
//! The Ed25519 private key exists only on the signer host. The launcher pins
//! the public key below, verifies the signed release document, checks the
//! encrypted container hash, then checks every protected plaintext path after
//! the Guard has mounted it. A user who extracts a decryption key can read the
//! volume, but cannot produce a modified container that verifies here.

use anyhow::{anyhow, bail, ensure, Context, Result};
use base64::Engine;
use ring::signature::{self, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DOMAIN: &[u8] = b"ESOV1-RELEASE-V1\n";
const PINNED_KEY_ID: &str = "387c3767f55a77569b0951e07cfce1244a2c1da8398e2adc4ebdb3c9ae384ab5";
const PINNED_RAW_PUBLIC_KEY: &str = "AYKcRvI7ya-pstGhZySCn9ZU3_CjPcKjwQlpQ9ZwWPc";
const CLOCK_SKEW_SECONDS: u64 = 300;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SignedEnvelope {
    schema: String,
    alg: String,
    key_id: String,
    payload: String,
    signature: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReleasePayload {
    schema: String,
    key_id: String,
    sequence: u64,
    issued_at: u64,
    not_after: u64,
    app: String,
    version: String,
    container_sha256: String,
    container_size: u64,
    protected_roots: Vec<String>,
    files: Vec<ReleaseFile>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReleaseFile {
    path: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone)]
pub struct ReleaseManifest {
    inner: ReleasePayload,
}

#[derive(Serialize, Deserialize)]
struct SequenceState {
    key_id: String,
    last_sequence: u64,
}

fn safe_relative_path(value: &str) -> bool {
    if value.is_empty() || value.len() > 512 || value.contains('\\') || value.starts_with('/') {
        return false;
    }
    value.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && !part
                .chars()
                .any(|ch| ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
    })
}

fn is_hex64(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn check_hex64(name: &str, value: &str) -> Result<()> {
    ensure!(is_hex64(value), "{name} 不是 SHA-256 十六进制值");
    Ok(())
}

impl ReleaseManifest {
    /// Verify the Ed25519 envelope with the pinned server key and validate the
    /// signed payload against the local clock. No unsigned fallback exists.
    pub fn verify_document(text: &str, now: u64) -> Result<Self> {
        let envelope: SignedEnvelope =
            serde_json::from_str(text).context("安全发布清单 JSON 无效")?;
        ensure!(
            envelope.schema == "esov1.signed-release.v1" && envelope.alg == "Ed25519",
            "不支持的发布签名格式"
        );
        ensure!(
            envelope.key_id == PINNED_KEY_ID,
            "发布签名 keyId 不是 PureSurvive 固定的服务器密钥"
        );
        let raw_key = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(PINNED_RAW_PUBLIC_KEY)
            .context("内置发布公钥无效")?;
        let payload_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&envelope.payload)
            .context("发布签名 payload 不是有效 base64url")?;
        let signature_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(&envelope.signature)
            .context("发布签名不是有效 base64url")?;
        let mut input = Vec::with_capacity(DOMAIN.len() + payload_bytes.len());
        input.extend_from_slice(DOMAIN);
        input.extend_from_slice(&payload_bytes);
        UnparsedPublicKey::new(&signature::ED25519, &raw_key)
            .verify(&input, &signature_bytes)
            .map_err(|_| anyhow!("服务器发布签名校验失败：容器清单可能被修改"))?;

        let payload: ReleasePayload =
            serde_json::from_slice(&payload_bytes).context("签名清单 payload 字段无效")?;
        ensure!(
            payload.schema == "esov1.release.v1"
                && payload.key_id == PINNED_KEY_ID
                && payload.app == "puresurvive",
            "签名清单的应用、keyId 或 schema 不匹配"
        );
        ensure!(
            !payload.version.is_empty() && payload.version.len() <= 64,
            "签名清单版本字段无效"
        );
        ensure!(payload.sequence > 0, "签名清单序号无效");
        ensure!(
            payload.issued_at <= now + CLOCK_SKEW_SECONDS,
            "签名清单签发时间晚于本机时钟过多"
        );
        ensure!(payload.not_after > now, "服务器发布签名已过期");
        ensure!(payload.not_after > payload.issued_at, "签名清单有效期无效");
        check_hex64("containerSha256", &payload.container_sha256)?;
        ensure!(payload.container_size > 0, "签名容器大小无效");
        ensure!(
            !payload.protected_roots.is_empty() && payload.protected_roots.len() <= 64,
            "签名清单没有受保护路径"
        );
        for root in &payload.protected_roots {
            ensure!(safe_relative_path(root), "签名清单受保护根路径不安全");
            for other in &payload.protected_roots {
                ensure!(
                    other == root || !other.starts_with(&format!("{root}/")),
                    "签名清单受保护根路径不能嵌套"
                );
            }
        }
        ensure!(payload.files.len() <= 20_000, "签名清单文件数量过多");
        let mut seen = BTreeSet::new();
        for file in &payload.files {
            ensure!(safe_relative_path(&file.path), "签名清单包含不安全文件路径");
            ensure!(seen.insert(file.path.clone()), "签名清单包含重复文件");
            check_hex64("文件 SHA-256", &file.sha256)?;
            ensure!(
                payload
                    .protected_roots
                    .iter()
                    .any(|root| file.path == *root || file.path.starts_with(&format!("{root}/"))),
                "签名清单文件不在受保护路径内"
            );
        }
        Ok(Self { inner: payload })
    }

    #[allow(dead_code)]
    pub fn version(&self) -> &str {
        &self.inner.version
    }

    #[allow(dead_code)]
    pub fn key_id(&self) -> &str {
        &self.inner.key_id
    }

    pub fn sequence(&self) -> u64 {
        self.inner.sequence
    }

    #[allow(dead_code)]
    pub fn protected_roots(&self) -> &[String] {
        &self.inner.protected_roots
    }

    /// Bind the approval to the exact encrypted bytes that will be unlocked.
    pub fn verify_container(&self, container: &Path) -> Result<()> {
        let metadata = fs::metadata(container).context("无法读取签名容器元数据")?;
        ensure!(metadata.is_file(), "签名容器不是普通文件");
        ensure!(
            metadata.len() == self.inner.container_size,
            "容器大小与服务器签名清单不一致"
        );
        let actual = sha256_file(container)?;
        ensure!(
            actual == self.inner.container_sha256,
            "容器 SHA-256 与服务器签名不一致：.eso 已被替换或修改"
        );
        Ok(())
    }

    /// Compare protected roots with the mounted plaintext. Missing, extra,
    /// replaced, symlinked or non-regular entries all fail closed.
    pub fn verify_mount(&self, mount: &Path) -> Result<()> {
        let expected: BTreeMap<&str, &ReleaseFile> = self
            .inner
            .files
            .iter()
            .map(|file| (file.path.as_str(), file))
            .collect();
        for root in &self.inner.protected_roots {
            let root_path = mount.join(root);
            let mut actual = BTreeSet::new();
            collect_plain_paths(&root_path, root, &mut actual)?;
            let approved: BTreeSet<String> = expected
                .keys()
                .filter(|path| **path == root || path.starts_with(&format!("{root}/")))
                .map(|path| (*path).to_string())
                .collect();
            if actual != approved {
                let extra = actual.difference(&approved).next().cloned();
                let missing = approved.difference(&actual).next().cloned();
                bail!(
                    "受保护路径内容与服务器签名不一致（多出: {}；缺少: {}）",
                    extra.unwrap_or_else(|| "无".into()),
                    missing.unwrap_or_else(|| "无".into())
                );
            }
            for path in approved {
                let file = expected[path.as_str()];
                let absolute = mount.join(&file.path);
                let metadata = fs::metadata(&absolute)?;
                ensure!(
                    metadata.is_file() && metadata.len() == file.size,
                    "受保护文件大小不符：{}",
                    file.path
                );
                ensure!(
                    sha256_file(&absolute)? == file.sha256.to_ascii_lowercase(),
                    "受保护文件哈希不符：{}",
                    file.path
                );
            }
        }
        Ok(())
    }
}

fn collect_plain_paths(path: &Path, relative: &str, out: &mut BTreeSet<String>) -> Result<()> {
    let metadata =
        fs::symlink_metadata(path).with_context(|| format!("缺少受保护路径：{relative}"))?;
    ensure!(
        !metadata.file_type().is_symlink(),
        "受保护路径不允许符号链接：{relative}"
    );
    if metadata.is_file() {
        out.insert(relative.to_string());
        return Ok(());
    }
    ensure!(metadata.is_dir(), "受保护路径包含非普通文件：{relative}");
    for entry in fs::read_dir(path).with_context(|| format!("无法读取受保护目录：{relative}"))?
    {
        let entry = entry?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow!("受保护目录存在非 UTF-8 文件名：{relative}"))?;
        ensure!(
            !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']),
            "受保护目录存在异常文件名：{relative}"
        );
        collect_plain_paths(&entry.path(), &format!("{relative}/{name}"), out)?;
    }
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file =
        File::open(path).with_context(|| format!("无法打开文件计算哈希：{}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn unix_now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("系统时钟早于 Unix 纪元")?
        .as_secs())
}

pub fn manifest_path() -> Result<PathBuf> {
    Ok(crate::storage::eso_dir()?.join("release-pure.signed.json"))
}

pub fn state_path() -> Result<PathBuf> {
    Ok(crate::storage::eso_dir()?.join("release-sequence.json"))
}

/// Load and cryptographically verify the release document. Missing document
/// or wrong key is fatal when ESOV1 protection is enabled.
pub fn load_and_verify(path: &Path, now: u64) -> Result<ReleaseManifest> {
    let text = fs::read_to_string(path).with_context(|| {
        format!(
            "缺少服务器签名的纯生存发布清单：{}。请安装管理员签发的清单后再启用 ESOV1 反修改。",
            path.display()
        )
    })?;
    ReleaseManifest::verify_document(&text, now)
}

/// Local anti-rollback check. This raises casual rollback cost; the online
/// server must still enforce its own latest-sequence policy.
pub fn check_sequence(manifest: &ReleaseManifest, path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let state: SequenceState =
        serde_json::from_slice(&fs::read(path)?).context("本地发布序列状态损坏")?;
    if state.key_id == PINNED_KEY_ID && manifest.sequence() <= state.last_sequence {
        bail!(
            "拒绝回放旧发布清单：签名序号 {} 不高于本机已接受的 {}",
            manifest.sequence(),
            state.last_sequence
        );
    }
    Ok(())
}

/// Commit only after signature, container, mounted protected files and local
/// sequence have all been accepted.
pub fn commit_sequence(manifest: &ReleaseManifest, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let state = SequenceState {
        key_id: PINNED_KEY_ID.to_string(),
        last_sequence: manifest.sequence(),
    };
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().context("发布序列状态路径无效")?)?;
    temp.write_all(&serde_json::to_vec(&state)?)?;
    temp.as_file().sync_all()?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    temp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fixture() -> &'static str {
        include_str!("../../tests/fixtures/server-smoke.signed.json")
    }

    #[test]
    fn server_signed_smoke_document_verifies_with_pinned_key() {
        let manifest = ReleaseManifest::verify_document(fixture(), 1_798_870_000).unwrap();
        assert_eq!(manifest.sequence(), 1);
        assert_eq!(manifest.version(), "server-smoke");
        assert_eq!(manifest.protected_roots(), ["mods"]);
    }

    #[test]
    fn modified_payload_or_wrong_key_is_rejected() {
        let mut doc: serde_json::Value = serde_json::from_str(fixture()).unwrap();
        doc["payload"] = json!(format!(
            "{}A",
            doc["payload"].as_str().unwrap().trim_end_matches('A')
        ));
        assert!(ReleaseManifest::verify_document(&doc.to_string(), 1_798_870_000).is_err());
        let other = "A".repeat(43);
        doc["signature"] = json!(other);
        assert!(ReleaseManifest::verify_document(&doc.to_string(), 1_798_870_000).is_err());
    }

    #[test]
    fn expired_or_future_document_is_rejected() {
        assert!(ReleaseManifest::verify_document(fixture(), 4_000_000_000).is_err());
        assert!(ReleaseManifest::verify_document(fixture(), 1_700_000_000).is_err());
    }

    #[test]
    fn protected_roots_require_exact_files_and_hashes() {
        let mut payload = ReleasePayload {
            schema: "esov1.release.v1".into(),
            key_id: PINNED_KEY_ID.into(),
            sequence: 2,
            issued_at: 100,
            not_after: 1000,
            app: "puresurvive".into(),
            version: "test".into(),
            container_sha256: "a".repeat(64),
            container_size: 8,
            protected_roots: vec!["mods".into()],
            files: vec![ReleaseFile {
                path: "mods/a.jar".into(),
                size: 3,
                sha256: sha256_bytes(b"abc"),
            }],
        };
        let manifest = ReleaseManifest {
            inner: payload.clone(),
        };
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        fs::write(dir.path().join("mods/a.jar"), b"abc").unwrap();
        manifest.verify_mount(dir.path()).unwrap();
        fs::write(dir.path().join("mods/a.jar"), b"abd").unwrap();
        assert!(manifest.verify_mount(dir.path()).is_err());
        fs::write(dir.path().join("mods/a.jar"), b"abc").unwrap();
        fs::write(dir.path().join("mods/extra.jar"), b"x").unwrap();
        assert!(manifest.verify_mount(dir.path()).is_err());
        fs::remove_file(dir.path().join("mods/extra.jar")).unwrap();
        fs::create_dir_all(dir.path().join("mods/nested")).unwrap();
        fs::write(dir.path().join("mods/nested/b.jar"), b"x").unwrap();
        assert!(manifest.verify_mount(dir.path()).is_err());
        // Extra paths outside protected roots are not rejected here.
        fs::remove_dir_all(dir.path().join("mods/nested")).unwrap();
        fs::write(dir.path().join("saves.txt"), b"allowed-outside-root").unwrap();
        manifest.verify_mount(dir.path()).unwrap();
        payload.files.clear();
        assert!(ReleaseManifest { inner: payload }
            .verify_mount(dir.path())
            .is_err());
    }

    fn sha256_bytes(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    #[test]
    fn sequence_cannot_rollback_for_same_key() {
        let manifest = ReleaseManifest {
            inner: ReleasePayload {
                schema: "esov1.release.v1".into(),
                key_id: PINNED_KEY_ID.into(),
                sequence: 2,
                issued_at: 100,
                not_after: 1000,
                app: "puresurvive".into(),
                version: "test".into(),
                container_sha256: "a".repeat(64),
                container_size: 8,
                protected_roots: vec!["mods".into()],
                files: vec![],
            },
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sequence.json");
        check_sequence(&manifest, &path).unwrap();
        commit_sequence(&manifest, &path).unwrap();
        assert!(check_sequence(&manifest, &path).is_err());
        let higher = ReleaseManifest {
            inner: ReleasePayload {
                sequence: 3,
                ..manifest.inner.clone()
            },
        };
        check_sequence(&higher, &path).unwrap();
    }
}
