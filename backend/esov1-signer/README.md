# ESOV1 release signer

服务器侧 Ed25519 发布清单签名微服务。Node.js 20 标准库实现，无 npm 依赖；只在本机回环 `127.0.0.1:39181` 监听。它不保存 ESOV1 写密钥/读密钥或 `.eso` 明文，只保管服务器签名私钥并给管理员提交的发布清单元数据签名。

## 协议

- `GET /health`：服务状态与 `keyId`。
- `GET /v1/public-key`：Ed25519 公钥（SPKI DER 与 raw 32 字节的 base64url）及 keyId。
- `POST /v1/admin/sign`：仅本机管理员管理凭据可调用。请求体 `esov1.sign-request.v1`；服务验证字段、路径和大小，添加全局单调 `sequence`、`issuedAt`、keyId，规范化 JSON 后签名，返回 `esov1.signed-release.v1`。
- `POST /v1/admin/publish`：管理员提交 `{schema:"esov1.publish-request.v1", request:<sign request>, contentKey:<32 字节 base64url>}`；服务签清单并把 envelope 与 CK 私密保存到 `<state>/releases/<sequence>.json`（Linux mode 0600），响应只返回公开 envelope，不返回 CK。
- `POST /v1/admin/tokens`：管理员签发启动器领取令牌（`esov1.token-request.v1`），服务只保存 SHA-256 哈希/label/时间/撤销标志；明文令牌只返回一次。`POST /v1/admin/tokens/revoke` 可撤销。
- `GET /v1/release/current`：启动器 Bearer 领取令牌鉴权；只返回最新发布 envelope、短期 CK、`leaseExpiresAt`（服务时间+300 秒）、keyId，`Cache-Control: no-store`。无有效/已撤销令牌 401，无发布 404。CK 不在日志/响应错误中出现。
- 签名输入是固定域分隔 `ESOV1-RELEASE-V1\n` + 确定性的规范 JSON（键排序、仅安全整数）的 UTF-8 字节。签名算法 Ed25519。
- 客户端验签后必须验证 `app=puresurvive`、keyId、版本/清单、单调 sequence、时效、容器与受保护路径文件摘要。签名私钥永不出服务器；管理员凭据与私钥均为 root-only systemd credential，服务进程是 DynamicUser。
- 服务签名失败或状态无法持久化时默认不返回签名；序列在签名响应前原子落盘，重启不回退。

## 服务器目录

- `/opt/esov1-signer/`：本目录的服务代码（root-owned，不使用 npm install）。
- `/etc/esov1-signer/signing-key.pem`：Ed25519 私钥，`root:root 0600`。
- `/etc/esov1-signer/admin-token`：管理员 Bearer 凭据，`root:root 0600`；不要放进客户端或日志。
- `/etc/esov1-signer/public-key.json`：公钥文档，可复制到客户端仓库。
- `/var/lib/esov1-signer/state.json`：DynamicUser 的单调 sequence 状态。
- `/var/lib/esov1-signer/releases/`：v3 已发布 envelope + CK，服务用户 0700/文件 0600，不对外静态服务。
- `/var/lib/esov1-signer/launcher-tokens.json`：只保存启动器令牌哈希与撤销状态。
- `/etc/systemd/system/esov1-signer.service`：隔离服务单元。

## 部署命令（在服务器执行）

```bash
install -d -m 0700 /etc/esov1-signer /opt/esov1-signer
node /opt/esov1-signer/keygen.cjs /etc/esov1-signer
openssl rand -base64 48 > /etc/esov1-signer/admin-token
chmod 600 /etc/esov1-signer/signing-key.pem /etc/esov1-signer/admin-token
install -m 0644 /opt/esov1-signer/esov1-signer.service /etc/systemd/system/esov1-signer.service
systemctl daemon-reload
systemctl enable --now esov1-signer.service
curl --fail http://127.0.0.1:39181/health
```

管理员签名在服务器本机运行：

```bash
node /opt/esov1-signer/admin-cli.cjs sign /root/release-request.json /root/release.signed.json
```

管理 CLI 只通过本机回环 HTTP 认证，不打印 token、不打印私钥。客户端发布物只需 `public-key.json` 和服务器签好的 `.signed.json`。真实 `.eso` 解密密钥与服务器私钥没有关系；不要为了签名把用户密钥上传到服务器。

## 本地测试

```bash
node --test test/signer.test.cjs
```
