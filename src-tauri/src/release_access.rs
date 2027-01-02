//! Launcher side of the ESOV1 v3 release/key delivery protocol.
//!
//! The launcher persists only the pinned Ed25519 public key. After login it
//! requests the latest signed release and a short-lived content key (CK).
//! The CK is kept in zeroizing memory and never written to config/logs/disk.

use crate::release::ReleaseManifest;
use anyhow::{bail, ensure, Context, Result};
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

const MAX_RESPONSE: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReleaseAccess {
    schema: String,
    key_id: String,
    release: Value,
    content_key: String,
    lease_expires_at: u64,
}

/// A verified release plus the temporary symmetric CK needed to decrypt it.
/// This type intentionally has no Serialize implementation and its key bytes
/// are wiped on drop. It confers read/decrypt ability only; write authority is
/// an Ed25519 private key that never reaches the launcher.
pub struct ContentLease {
    manifest: ReleaseManifest,
    content_key: Zeroizing<Vec<u8>>,
    lease_expires_at: u64,
}

impl Drop for ContentLease {
    fn drop(&mut self) {
        self.content_key.zeroize();
    }
}

impl ContentLease {
    #[allow(dead_code)]
    pub fn manifest(&self) -> &ReleaseManifest {
        &self.manifest
    }

    #[allow(dead_code)]
    pub fn content_key(&self) -> &[u8] {
        &self.content_key
    }

    #[allow(dead_code)]
    pub fn lease_expires_at(&self) -> u64 {
        self.lease_expires_at
    }
}

/// Validate a response body. Kept pure so it can be tested against real server
/// signer output without embedding any access token or private material.
pub fn parse_access_response(text: &str, now: u64) -> Result<ContentLease> {
    let access: ReleaseAccess =
        serde_json::from_str(text).context("ESOV1 v3 领取响应 JSON 无效")?;
    ensure!(
        access.schema == "esov1.release-access.v1",
        "ESOV1 v3 领取响应 schema 不匹配"
    );
    ensure!(access.lease_expires_at > now, "ESOV1 v3 内容密钥租约已过期");
    let key = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(&access.content_key)
        .context("内容密钥不是有效 base64url")?;
    ensure!(key.len() == 32, "内容密钥不是 256 位");
    ensure!(key.iter().any(|byte| *byte != 0), "内容密钥不能全零");
    let manifest = ReleaseManifest::verify_document(&access.release.to_string(), now)?;
    ensure!(
        manifest.key_id() == access.key_id,
        "领取响应 keyId 与签名清单不匹配"
    );
    Ok(ContentLease {
        manifest,
        content_key: Zeroizing::new(key),
        lease_expires_at: access.lease_expires_at,
    })
}

fn access_endpoint(base: &str) -> Result<reqwest::Url> {
    let mut endpoint = reqwest::Url::parse(base).context("ESOV1_RELEASE_URL 不是有效 URL")?;
    ensure!(
        endpoint.username().is_empty() && endpoint.password().is_none(),
        "发布服务 URL 不能包含凭据"
    );
    match endpoint.scheme() {
        "https" => {}
        "http" if matches!(endpoint.host_str(), Some("127.0.0.1" | "localhost" | "::1")) => {}
        _ => bail!("发布服务必须使用 HTTPS（仅本机回环测试允许 HTTP）"),
    }
    endpoint.set_query(None);
    endpoint.set_fragment(None);
    let path = format!(
        "{}/v1/release/current",
        endpoint.path().trim_end_matches('/')
    );
    endpoint.set_path(&path);
    Ok(endpoint)
}

/// Fetch the latest public release. A launcher token is optional: when supplied
/// it uses the authenticated endpoint for private/test distributions; without
/// it, uses the public endpoint for the publicly available launcher.
#[allow(dead_code)]
pub fn fetch_current_release(
    base: &str,
    launcher_token: Option<&str>,
    now: u64,
) -> Result<ContentLease> {
    let endpoint = access_endpoint(base)?;
    let path = if let Some(token) = launcher_token {
        ensure!(token.len() >= 32, "领取令牌长度不足");
        format!(
            "{}/v1/release/current",
            endpoint.as_str().trim_end_matches('/')
        )
    } else {
        format!(
            "{}/v1/release/public",
            endpoint.as_str().trim_end_matches('/')
        )
    };
    let http = reqwest::blocking::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(20))
        .build()?;
    let mut request = http.get(path).header("accept", "application/json");
    if let Some(token) = launcher_token {
        request = request.bearer_auth(token);
    }
    let response = request.send().context("无法连接 ESOV1 发布服务")?;
    ensure!(
        response.status().is_success(),
        "ESOV1 发布服务拒绝领取（HTTP {}）",
        response.status()
    );
    let content_length = response.content_length().unwrap_or(0) as usize;
    ensure!(content_length <= MAX_RESPONSE, "ESOV1 领取响应过大");
    let bytes = response.bytes().context("无法读取 ESOV1 领取响应")?;
    ensure!(bytes.len() <= MAX_RESPONSE, "ESOV1 领取响应过大");
    let text = std::str::from_utf8(&bytes).context("ESOV1 领取响应不是 UTF-8")?;
    parse_access_response(text, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn access_json(key: &str, lease_expires_at: u64) -> String {
        let release: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/server-smoke.signed.json"
        ))
        .unwrap();
        serde_json::json!({
            "schema": "esov1.release-access.v1",
            "keyId": release["keyId"],
            "release": release,
            "contentKey": key,
            "leaseExpiresAt": lease_expires_at
        })
        .to_string()
    }

    #[test]
    fn accepts_only_signed_release_and_256_bit_temporary_key() {
        let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]);
        let lease =
            parse_access_response(&access_json(&key, 1_798_870_300), 1_798_870_000).unwrap();
        assert_eq!(lease.manifest().sequence(), 1);
        assert_eq!(lease.content_key(), &[7u8; 32]);
        assert_eq!(lease.lease_expires_at(), 1_798_870_300);
    }

    #[test]
    fn rejects_expired_lease_wrong_key_size_or_tampered_signed_release() {
        let key = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 32]);
        assert!(parse_access_response(&access_json(&key, 1_798_869_999), 1_798_870_000).is_err());
        let short = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode([7u8; 31]);
        assert!(parse_access_response(&access_json(&short, 1_798_870_300), 1_798_870_000).is_err());
        let mut value: Value = serde_json::from_str(&access_json(&key, 1_798_870_300)).unwrap();
        value["release"]["signature"] = Value::String("A".repeat(86));
        assert!(parse_access_response(&value.to_string(), 1_798_870_000).is_err());
    }

    #[test]
    fn plaintext_http_is_only_allowed_for_loopback() {
        assert!(access_endpoint("http://127.0.0.1:39181").is_ok());
        assert!(access_endpoint("http://localhost:39181/base").is_ok());
        assert!(access_endpoint("https://release.example.test").is_ok());
        assert!(access_endpoint("http://release.example.test").is_err());
        assert!(access_endpoint("https://user:secret@release.example.test").is_err());
    }
}
