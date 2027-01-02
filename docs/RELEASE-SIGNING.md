# ESOV1 服务器签名发布清单

## 目标与安全边界

ESOV1 的读/写/恢复密钥在 v2 格式中包裹同一个 DEK，因此只读密钥在密码学上也足以重新加密容器。靠隐藏客户端内的写密钥不能防住能够调试或反编译的玩家。本轮增加服务器 Ed25519 签名，把“修改权限”从客户端秘密改成服务器私钥授权：

- 客户端只固定 Ed25519 公钥；私钥只在服务器 `/etc/esov1-signer/signing-key.pem`（root 0600，systemd credential）。
- 服务器运行隔离的 Node 服务 `esov1-signer`，只监听本机回环 `127.0.0.1:39181`；DynamicUser、无 capabilities、ProtectSystem=strict、只允许回环 IP。公钥 keyId `387c3767f55a77569b0951e07cfce1244a2c1da8398e2adc4ebdb3c9ae384ab5`。
- 管理员签名凭据 root-only，不在仓库、客户端或日志。普通客户端没有签名接口；直接连接公钥端点只能读公钥。
- 服务只签 `esov1.release.v1` 的发布清单，不能签任意二进制或任意哈希。签发有单调全局 sequence，状态原子保存；重启不回退。
- 原型实测服务器 `lastSequence=1`（该序号用于服务器自测夹具，不是正式发布）。

## 清单内容与验签

管理员提交 `esov1.sign-request.v1`，字段：

```json
{
  "schema": "esov1.sign-request.v1",
  "app": "puresurvive",
  "version": "0.2.3",
  "containerSha256": "<解锁前 .eso 文件 SHA-256>",
  "containerSize": 123456,
  "notAfter": 1800000000,
  "protectedRoots": ["mods", "config", "resourcepacks", "shaderpacks"],
  "files": [
    { "path": "mods/example.jar", "size": 123, "sha256": "<明文文件 SHA-256>" }
  ]
}
```

实际受保护根由发布方按“任何可影响作弊面的路径都不可由用户修改”确定；`mods` 绝不允许用户写入或新增文件。只允许在受保护根内出现清单列出的普通文件；任何额外文件、缺失文件、替换、大小/哈希变化、符号链接都拒绝。根外文件不由本次本地校验判定，存档/选项等是否允许修改由发布策略决定，绝不能再把模组放入可写目录。路径必须相对、无 `..`、无反斜杠、无盘符，不允许嵌套根；每个文件必须位于某个受保护根下。服务端验证失败默认不签名。

服务返回 `esov1.signed-release.v1` envelope：`payload` 是规范化 JSON（键排序、仅安全整数）的 base64url；签名输入为固定域分隔 `ESOV1-RELEASE-V1\n` + payload 字节；`signature` 为 Ed25519 原始签名 base64url。签名覆盖 app、version、keyId、sequence、issuedAt、notAfter、containerSha256/Size、protectedRoots 与全部文件元数据。

客户端 `src-tauri/src/release.rs` 固定 `src-tauri/esov1-release-key.json` 的 raw 公钥/keyId，验证：

1. envelope 的 schema、Ed25519、keyId 必须是固定服务器公钥；
2. Ed25519 签名、payload schema/app/keyId、有效期、序号和路径规则；
3. `.eso` 文件大小与 SHA-256 必须匹配签名清单；
4. Guard 挂载后，逐项检查受保护根递归文件集合、大小、SHA-256，拒绝额外/缺失/符号链接/非普通文件；
5. 全部通过才写 `<安装目录>\data\eso\release-sequence.json` 并允许继续启动。

`antitamper.rs` 在启用 ESOV1 反修改时强制执行本流程，**没有未签名回退**：缺少 `<安装目录>\data\eso\release-pure.signed.json`、错误公钥、过期或序号回放都会在启动前失败关闭。没有服务器签名的旧测试容器将不能再开启反修改。

### Minecraft 客户端是运行时从镜像拉取的

仓库不包含 Minecraft/Fabric 客户端源码。`mc.json` 是 Mojang 26.3 元数据（主类 `net.minecraft.client.main.Main`，`downloads.client` SHA-1 `e877b6a07acd633fb3bb475002175cec036e7b87`，41,483,720 字节）；`fabric.json` 是 Fabric Loader 0.20.1 元数据；`lock.cjs` 在开发/构建时把它们和 Modrinth 项目 API 转成 `src-tauri/files.json`（83 项）：

- 74 项来自 Bmclapi2：Minecraft `client.jar`、Fabric Loader、72 个库、authlib-injector `agent.jar` 和资源索引等；1 项 Adoptium JRE 来自清华 TUNA；7 个模组 + 1 个光影来自 `mod.mcimirror.top`。
- 运行时 `main.rs` 把 `files.json` `include_str!` 编译进程序；`FileSpec.ensure` 下载到临时文件，按 40/64/128 位十六进制选择 SHA-1/SHA-256/SHA-512 校验后原子落盘；`check()` 检查 `mods/shaderpacks/resourcepacks` 白名单、额外文件、链接、哈希；启动前重建固定 classpath，逐个校验 wanted 文件并固定 JVM 参数/移除可注入环境。`mc.json`/`fabric.json` 原始上游 URL 不是运行时直接信任源。
- 这些哈希是本地编译进来的完整性根，能防普通镜像篡改下载内容，但**不是服务器签名**：能改启动器或运行自定义启动器的人可以同时改 `files.json`/跳过检查。要冒充“官方客户端”，生产签名清单必须覆盖最终下载的全部客户端组件，而不只是 `.eso` 或 `mods`：至少 `mods`（精确集合）、`libs`（含 `client.jar`、Fabric Loader、全部库）、`agent.jar`、`java.zip`、`shaderpacks`、`resourcepacks`，以及资源索引/需要的 assets。服务器还应校验客户端版本/发布序号或做运行期验证，不能只信任本机验签回执。
- **本轮已修时序绕过**：原验签发生在 `antitamper::begin`（挂载之后），随后 `launch()` 才执行 `install()` 从不同镜像下载/替换文件再启动 JVM，验签后替换不受保护。现在 `Protection.verify_release(&dir)` 在 `install()` 完成、JVM 启动之前再次逐项验证服务器清单；失败会 Drop Protection 丢弃覆盖层并拒绝启动。`java.zip` 通过签名/哈希校验后才解压到临时目录；临时目录解压后的 JVM 文件仍需服务器运行期验证或更严格受控运行时，因为本机用户仍可控制自己的临时目录。

## 管理员签名流程

在服务器本机（通常经现有 SSH 通道）由 root 运行：

```bash
node /opt/esov1-signer/admin-cli.cjs sign /root/release-request.json /root/release.signed.json
```

`admin-cli.cjs` 从 `/etc/esov1-signer/admin-token` 读取凭据，只提交到回环，不打印 token 或私钥。将签好的 `release.signed.json` 通过安全发布渠道放到客户端的 `<安装目录>\data\eso\release-pure.signed.json`，不要公开管理员 token。正式发布应由受控发布机/CI在验证 `.eso` 与文件列表后提交；不要允许普通玩家触发签名，也不要把 ESOV1_WRITE_KEY 上传到 signer。

服务器部署：

- `/opt/esov1-signer/`：服务代码（root-owned 0755/0644，Node 20 标准库，无 npm 依赖）。
- `/etc/esov1-signer/`：signing-key.pem 0600 root、admin-token 0600 root、public-key.json 0644。
- `/etc/systemd/system/esov1-signer.service`：已启用并运行，监听 127.0.0.1:39181。
- `/var/lib/esov1-signer/state.json`：单调 sequence，初始自测后为 1。
- 仅新增独立服务，不改动现有 Minecraft/MCSManager/hope-signal。

## 当前已验证 / 仍待完成

- Node 标准库测试 4/4：规范 JSON、签名/篡改拒绝、路径/字段验证、管理员认证、HTTP 公钥、跨重启 sequence 单调。
- Rust 测试用真实服务器生成的 sequence=1 冒烟 envelope 验签通过，公钥不匹配、篡改、过期/未来签发、回放、额外模组、修改哈希均拒绝。
- 服务器服务 active，密钥/令牌权限 600 root，服务 DynamicUser，仅回环监听。
- **这是第一层“不可变发布审批”**：当前 Guard 仍使用客户端环境变量中的写密钥和可写覆盖层，能写回任何被允许写入的挂载路径；所以签名可以阻止伪造容器在下次反修改启动时通过，但还不能在本次游戏会话中阻止被批准进程写入模组目录，也不能防止用户在运行期注入/内存修改。下一步必须把 Guard 挂载改为只读受保护根或路径级拒绝写入，并把合法存档/选项放进明确的可写白名单路径；同时游戏服务器在线校验发布序号、受保护状态和玩家行为，不能只信本地验签回执。
- 本地 sequence 状态文件由用户可控制，可被删除以尝试旧清单回放；服务器必须保存并强制最新签名序号/发布策略，离线本地状态只提高随手回滚成本。
- 目前只签了服务器自测冒烟文档，尚无真实 `.eso` 的生产签名清单；需要真实容器、经授权的明文受保护文件列表和管理员签发后才能在生产启用。

## v3 启动器第一阶段（已实现协议层）

目标：把“写权限/签名私钥”彻底移出客户端，客户端只有固定公钥和可被提取的短期 CK。

- 服务端新增 `POST /v1/admin/publish`：管理员提交已签请求和 32 字节 CK；服务创建单调 sequence 的 signed envelope，并把 envelope+CK 存储到 DynamicUser 的私密 `releases/<sequence>.json`；HTTP 响应仅含公开 envelope。
- 管理员通过 `POST /v1/admin/tokens` 签发启动器领取令牌（明文只返回一次，状态只保存哈希）；可 `POST /v1/admin/tokens/revoke` 撤销。
- `GET /v1/release/current` 只接受有效未撤销的启动器 Bearer 令牌，返回 `esov1.release-access.v1`：最新已签名 release envelope、keyId、`contentKey`（base64url 32 字节 CK）、`leaseExpiresAt`（服务时间 +300 秒），`Cache-Control: no-store`。401/404 不带密钥。服务已部署 active，未认证请求实测 401。
- Rust `release_access.rs`：`fetch_current_release` 只允许 HTTPS（仅 localhost/127.0.0.1/::1 测试可 HTTP，URL 不能含凭据）；令牌至少 32 字符、每会话外部提供，不编译进程序/不持久化/不打印；响应上限 8MB；`parse_access_response` 强制 schema/keyId、租约未过期、CK 32 字节非全零、再用固定 Ed25519 公钥验证 release。`ContentLease` 不实现 Serialize，以 `zeroize::Zeroizing<Vec<u8>>` 持有 CK，Drop 时清零。
- 测试：Node signer **5/5**（新增管理员发布/私有 CK/令牌领取/撤销 401）；Rust `cargo test --offline` **19 passed /3 ignored**（新增 CK 解析/过期/错长度/篡改签名拒绝/HTTP 限制）。
- **仍未完成**：`release_access` 尚未接进 Tauri 登录/设置 UI 或启动流程；目前启动器还没有一个可用的 v3 只读挂载路径。下一步必须在 Guard `EsoApiServer`/`GuardMountService` 增加 read-only mount（读角色不写回、无客户端写密钥），并把 Minecraft 的受保护根只读、合法写入目录分离；之后才制作第一个 v3 `.eso`。在此之前不要调用管理员 publish 装正式 CK。

### v3 第二轮：Guard 只读挂载 API（已实现并真机冒烟）

- `EsoWinFspMount.OpenReadOnlyAt(esoPath,key,mountPath)`：只接受非 Write 角色解锁的卷，不创建 COW/Guard 覆盖层；`EsoWinFspFileSystem` 在两覆盖层均为空时将所有创建/写入/删除/改名/截断回调返回写保护/MediaWriteProtected。
- `GuardMountService.MountReadOnly`：只允许 Read/Recovery 角色及 ISO 载荷；对 `.eso` 持 `FileShare.Read` 只读共享句柄；不创建加密覆盖层/store/WriteGuard，不提供 allow-client；Unmount(save=true) 实际返回 `Saved=false`，不进入写回。
- `EsoApiServer` 新增 `POST /v1/mount-readonly`（执行会话鉴权）：Write 角色/写凭据被 400 `write_credential_forbidden` 拒绝；`POST /v1/unmount` 允许只读挂载正常卸载，仍拒绝对只读会话执行 allow-client/revoke；写接口仍只 `canWrite` 可用。
- Rust `antitamper.rs`：`GuardClient.unlock_read_only` 拒绝 writable=true 的响应；`mount_read_only` 强制响应 `readOnly=true`；`Protection.read_only` 的 `approve_client` 不调用写守卫 allow-client；仍保留 release 验签与容器哈希检查。
- **真机冒烟（自包含 Eso.Studio.exe --guard-api + WinFsp + 示例只读密钥）**：解锁响应 `writable=false`；`/v1/mount-readonly` 返回 `readOnly=true`、`members=0`，挂载点可见 6 个根条目（README/assets/docs 等）；新建文件失败、向现有 README 追加失败；`/v1/unmount {save:true}` 返回 `saved=false`、`只读挂载已卸载，未写回容器`，挂载点自动消失，容器 SHA-256 完全不变。
- 自包含 Guard 运行时更新到 `esov1-runtime/win-x64.zip`，83,953,293 字节，SHA-256 `bc95ca212b9306e385107f71fec9ce6591ca3b194e970ddbe8ac1e98d585dd0a`；更新后启动器安装包 89,311,680 字节 hash `6cdac44e6bf51bec0c7adbb456dd6975a2a322415d118ca6eb8b141324e9473b`。
- **本轮仍未接线 v3 启动流程**：`begin` 还是 v2 写密钥路径；需要在下一轮新增 `begin_readonly`（调用 `fetch_current_release` 得 CK、只读解锁、mount-readonly、验签/校验清单）、让 Minecraft 从只读保护根读取而把日志/存档放到独立可写目录，并在 Tauri 登录后提供领取令牌。正式 `.eso` 仍需更后阶段制作。

### v3 第三轮：启动器只读路径已接线（无正式镜像验收）

- `antitamper::begin_readonly()` 已实现：从 `ESOV1_RELEASE_URL` / 每会话 `ESOV1_LAUNCHER_TOKEN` 调 `fetch_current_release`，只取短期 CK；校验响应/固定公钥签名/容器 SHA-256/本地序号，并强制服务器清单把 `mods` 列入 protectedRoots；CK 以 base64url 只读凭据交给 `unlock_read_only`，再 `mount_read_only`；验证挂载明文与清单后返回 `Protection{read_only:true}`，绝不读取 `ESOV1_WRITE_KEY`。
- `main.rs` 在设置开启反修改且存在 `ESOV1_RELEASE_URL` 时走 v3 `begin_readonly`；v3 禁止自定义 Java，跳过从镜像下载/写入挂载，只读验证镜像文件；JRE 临时目录移到独立可写目录。
- 新增 `v3_game.rs`：为服务器签名清单中的受保护目录创建 NTFS junction（例如 mods/shaderpacks/resourcepacks），指向只读 WinFsp 挂载；可写运行目录保持真实目录给 logs/saves/options；文件型根（agent.jar/java.zip）不复制。`--gameDir` 指向可写目录，agent/assets 从只读挂载绝对路径读取；退出后 Drop 只删除 junction，不跟随目标删除。Junction 单元测试通过：受保护 mods 可读、可写 options 留存、释放后链接消失而挂载内容还在。
- Rust `cargo test --locked` **20 passed / 3 ignored**；release 与安装器重打：安装器 89,323,563 字节 SHA-256 `4f083ceb0fbf974426502cda1c7bc2e2cbc91e46cb9782a005bdc839c97a30c8`；release 35,938,304 字节 SHA-256 `6e54a14ee0371441cdbf4a39d9a0801849cdc3edd11f8de362ddeed49f2defba`。
- **仍未真实验收**：没有正式 v3 `.eso`/CK/release，所以无法跑 `begin_readonly → Minecraft 完整启动` 的真实端到端；需下一轮制作测试 v3 release（仅测试密钥/测试容器）或正式后验证。Tauri 登录 UI 尚未把令牌传给 `ESOV1_LAUNCHER_TOKEN`；公网 HTTPS 入口尚未部署；服务器仍只回环监听。当前只提供进程环境变量接口给集成层，玩家安装版默认没有自动进入 v3（不会误用 v2 写密钥；没有设置该环境变量仍走旧的 v2 原型流程）。

### v3 第四轮：测试 release 与普通权限 Guard 宿主

- 仅测试用途：用当前 ESO CLI + 随机读/写密钥创建最小 `mods/dummy.jar` `.eso`（非正式容器）；通过服务器管理员 `/v1/admin/publish` 发布 `version=v3-e2e-test` sequence=2，并签发仅测试 launcher token。领取令牌测试后已 `/v1/admin/tokens/revoke` 返回 revoked=true，本地测试 CK/令牌/容器材料已删除。生产 signer 目前最新记录是该测试 release（无有效令牌，不可用于正式发布）；正式发布前请用新 sequence 并管理测试记录/策略。
- 解决 Guard 普通权限启动：自包含 Guard 的 `Eso.Studio.exe` 原来嵌 `requireAdministrator`，Rust `Command::new` 中等权限 CreateProcess 会 ERROR_ELEVATION_REQUIRED(740)。已仅对 Guard 运行时副本用 mt.exe 嵌 `asInvoker` 清单（不修改 ESOV1 GUI 统一版仍 requireAdministrator）；普通权限真机冒烟成功：Guard 就绪、只读 unlock/mount、写拒绝、unmount saved=false 均通过。运行时 zip 更新为 83,953,252 字节 SHA-256 `08571ed60e23b8fbfa121aefdcea13026548a4d93c5f9c947b8f72689e3b0e73`。
- 新安装器最终本轮 hash `11942456ebb4ad4f4009692412666d1a3fda8d39fd0399ab6684a3cfac3e1605`。
- 新增 ignored 实时测试 `antitamper::tests::live_v3_readonly_begin`（环境给 URL/token/container/mount/guard dir，不打印令牌/CK）；通过 SSH 回环隧道已真正执行到 `begin_readonly → sync_runtime → 普通权限 guard 启动`，但 Guard 会话启动测试容器内嵌 Host 时在 TLS 服务端凭据握手失败 `Win32Exception 0x8009030D`（SChannel “无法识别提供的安全凭据”），Guard 提前退出1，**实时测试仍 FAILED，不能声称端到端通过**。旧示例容器只用 Guard `--guard-api` 普通权限冒烟成功；差异需下轮定位（可能测试容器 stub/当前 Host 构建/运行时根路径/权限证书环境），并验证真实 Minecraft 启动。

### v3 第五轮：定位并修复 Host TLS 根因（受控 Guard profile）

- 根因：Rust `spawn_guard` 使用 `env_clear()` 只为白名单变量赋值，缺少 `APPDATA/LOCALAPPDATA`；当前 Host `CreateCertificate` 必须把临时 RSA 私钥导入 Windows 用户密钥容器才能被 SChannel 使用，无该环境时 `LoadPkcs12(UserKeySet)`/握手失败 0x8009030D。之前 PowerShell 直接启动继承完整环境所以成功。
- 对照实验：用 ProcessStartInfo 清空环境，仅保留白名单变量时失败；再将 `USERPROFILE/APPDATA/LOCALAPPDATA/TEMP/TMP` 指向 `D:\ESOV1-tools\v3-env-profile`（受控）后普通权限 Guard 就绪并解锁示例容器 `writable=false` 成功。
- 修复：`antitamper.rs::spawn_guard` 在安装目录 `data\guard-profile\{AppData\Roaming,AppData\Local,Temp}` 创建并注入受控环境变量；不使用真实用户的 `%APPDATA%/%LOCALAPPDATA%`，Guard 子进程仍 `env_clear`。这是纯便携数据布局的 Guard 内部 profile。
- Rust **20 passed / 4 ignored**；最终安装器 89,327,547 字节 SHA-256 `43fa344d45672c0736cc413cb9b92ab96ffa18fafcf52e0dd8b98535448289f5`；release 35,934,208 字节 SHA-256 `0d6d006f064b8e35dd2755d4d5e6018b4ab2d2a294ce43cd6ca6decaa9db9deb`。
- 仍没有用修复后的 Rust 再次跑完整 `live_v3_readonly_begin`（测试 token 已撤销、测试 CK 已删）；下一轮应重发仅测试 release/token 验证真实 `begin_readonly → Minecraft` 或继续 UI/HTTPS。目标继续 active。

### v3 第六轮：修复环境后重试，剩余问题是测试容器 Host stub

- 重新生成随机测试密钥/最小 `.eso`，发布仅测试 release sequence=3 version=v3-e2e-retest，并签发临时令牌；经 SSH 回环隧道再次运行修复后的真实 `live_v3_readonly_begin`。
- 结果仍 FAILED：Guard 仍在打开测试容器时因内嵌 Host SChannel 服务端凭据失败 `0x8009030D` 提前退出。旧示例 `.eso` 在相同受控 profile 环境下普通权限 Guard 解锁成功；因此第五轮环境修复是必要但不充分，**根因归结为测试容器所用新 `Eso.Host.exe` stub（11,928,348 B SHA-256 73797fbc…）与该容器/Host 的兼容性**，不是签名、CK、只读 ACL 或 Rust 领取失败。
- 下一轮应优先用旧版已验证可用的 Host stub（候选 `build\Unified\Eso.Host.exe` 12,006,561 B SHA-256 `2311f12310bbafdfaa821131f3776406889c40c30a2199002b8f439dc9a8fe2d`，或重新以不trim/正确发布参数构建的当前 Host）重建容器后重试；必要时对比 Host 的证书创建/trim 差异。不能把第五轮环境修复当作端到端通过。
- 第六轮测试 token 已撤销 `revoked=true`，本地测试 CK/令牌/容器材料已删除，隧道关闭。生产 signer 最新为测试 release sequence=3，无有效测试令牌；正式发布前管理测试记录。

### v3 第七轮：旧 Host stub 仍失败，问题指向新 CLI/容器生成链

- 用旧版 `build\Unified\Eso.Host.exe`（12,006,561 B，SHA-256 `2311f123…`）经当前 ESO CLI 新建最小 `.eso`；发布仅测试 release sequence=4 version=v3-e2e-oldhost，签发临时令牌，经隧道运行同一个真实 `live_v3_readonly_begin`。
- 结果仍 FAILED：Guard 仍在打开测试容器时提前退出1、未写就绪文件；因此“Host stub 太新”假设被否定，至少不是唯一原因。旧示例 `.eso` 在受控 profile 环境直启 Guard 成功，而新旧 Host 新生成的容器均失败，最可能差异在 **当前 ESO CLI 创建容器方式/传给 Host 的参数/容器格式版本** 或新测试容器与旧示例的容器头/ISO 写入层差异，需要抓 Guard/Host 命令行与启动日志逐层对比，不能继续猜 stub。
- 第七轮测试 token 已撤销 `revoked=true`，本地测试 CK/令牌/容器已删除，隧道关闭。生产 signer 最新为测试 release sequence=4，无有效测试令牌；正式发布前清理/覆盖测试记录。
- 未改动可执行文件/安装器；最终仍为上轮 89,327,547 字节 hash `43fa344d…`。

### v3 第八轮：真实 begin_readonly 端到端通过，定位 ASCII 运行时路径限制

- 对照：用当前 Host 新建最小测试容器，在纯 ASCII 运行时目录直启普通权限 Guard，就绪并解锁 `writable=false` 成功；同样的容器在含中文工作区的 Cargo 调试输出路径（`...\eso文件系统\...\target\debug\...\runtime\guard-...`）失败。因此剩余根因是 **Host 单文件/SChannel 不支持非 ASCII 运行时根路径**，不是 Host stub/容器/签名/CK。
- 将已编译的测试二进制复制到纯 ASCII `D:\ESOV1-tools\v3-ascii-run`，data/runtime 缓存随 exe 以 ASCII 路径创建；重新发布仅测试 release sequence=5 version=v3-e2e-ascii，签发临时令牌，经 SSH 隧道执行 `puresurvive-test.exe antitamper::tests::live_v3_readonly_begin --ignored --exact`：**1 passed, 0 failed**（9.75s），真实走完 `fetch_current_release → 固定公钥验签 → CK → 普通权限 Guard 启动 → 只读解锁/挂载 → 服务器清单/受保护 mods 校验 → 写保护拒绝 → 只读 unmount`，挂载点自动清理。
- 生产默认安装 `D:\PureSurvive` 为 ASCII；但用户若选择非 ASCII 安装路径，Guard runtime cache 将含中文并可能失败。发布要求/错误提示应限制 ASCII 安装目录或后续实现短路径/ASCII-safe 缓存；本轮未修改该路径选择逻辑，只记录限制。
- 第八轮测试 token 已撤销 `revoked=true`，本地测试 CK/令牌/容器/ASCII 二进制副本已删除，隧道关闭。生产 signer 最新为测试 release sequence=5，无有效 token；正式发布前清理/覆盖测试记录。
- 仍未实际启动 Minecraft 客户端/登录 UI/公网 HTTPS/正式 v3 `.eso`；基础只读启动链已端到端通过。

### v3 第九轮：非 ASCII 运行时路径显式预检

- `spawn_guard` 新增 `ensure_ascii_runtime`：发现运行时路径含非 ASCII 时，在启动 Host 前直接报“当前 v3 Host 限制…请安装到纯英文路径”，不再显示模糊 SChannel 0x8009030D。
- 单元测试 `guard_runtime_path_must_be_ascii_for_v3_host` 通过；Rust **21 passed / 4 ignored**。
- 最终安装器重建：89,330,856 字节 SHA-256 `f262311d7a0aa7d5c991fb20422a91b50c48020bc5a715c87797be42ac875f7`；release 35,932,672 字节 SHA-256 `3d6251e08858a96f76642692b84b847f907897d460b87d55afdf16800b742f11`。
- 基础只读链（领取 CK/验签/普通 Guard/只读挂载/写拒绝）已在 ASCII 路径端到端通过；仍缺 Tauri 登录 UI、公网 HTTPS、实际 Minecraft 进程启动/正式 v3 `.eso`。

### 公网 HTTPS 入口（已部署）

- 域名 `https://Duanruian.dpdns.org:65535`，Let's Encrypt 证书 CN/SAN `duanruian.dpdns.org`，有效期至 2027-04-02；TLS1.3 实测。80/443 被上游拦截（备案/运营商策略），65535 已由安全组放通。
- 证书通过 DNS-01 签发：Cloudflare 权威 NS（hal/daisy.ns.cloudflare.com）下 `_acme-challenge.duanruian.dpdns.org` TXT 验证。手动验证值已使用，后续 90 天续期需再次 DNS 验证/配置 Cloudflare API 自动续期。
- nginx 仅监听 65535 HTTPS（另有 80 返回404，公网不可达）：唯一位置 `location = /v1/release/current` 仅 GET，`limit_except GET deny all` 反代到 `127.0.0.1:39181`；`/v1/admin/*`、`/health`、`/` 全部 404。外部实测无认证 `/v1/release/current` 返回后端 `{"error":"unauthorized"}` 401，管理/健康/根均 nginx 404，证书链默认验证通过。
- 客户端领取 URL 默认为 `https://Duanruian.dpdns.org:65535`（可用环境变量 `ESOV1_RELEASE_URL` 覆盖用于自动化测试）；管理员接口仍只在本机回环，不经过公网 nginx。

### 测试阶段 UI 领取令牌（内存 only）

- `antitamper.rs` 默认领取地址改为 `https://Duanruian.dpdns.org:65535`（环境变量 `ESOV1_RELEASE_URL` 仍可覆盖用于自动化测试）。
- 新增 Tauri 命令 `v3_set_grant(token)` / `v3_clear_grant`：只保存在进程内存的 `Zeroizing<String>`，替换/清除/退出登录时清零；不写 settings/localStorage/日志。设置页增加“v3 测试领取令牌”密码输入、保存、清除按钮；令牌可由管理员接口签发后手工粘贴，仅用于测试环境，不是正式账号自动签发。
- 开启 ESOV1 反修改的 PureSurvive（Fabric）现在总是走 v3 `begin_readonly`，旧 v2 `ESOV1_WRITE_KEY` 覆盖层原型不再可达（Hope 仍明确拒绝）。
- Rust 测试仍 **21 passed / 4 ignored**；前端构建通过。最终安装器 89,343,841 字节 SHA-256 `0c18fd488f6247089c6429fcd5e0ac02c3804413a073f62214b2814494227b19`；release 35,936,256 字节 SHA-256 `738990c4a2c885536c8d584b54e079d83d97c7e35630ecce8ad10e5f23da94ca`。
- 尚未做正式账号自动获取 token；当前测试需管理员签发临时 token 并在设置中粘贴，而且测试 release 仍是 minimal dummy 容器，尚未完整 Minecraft 镜像启动。

### 公开启动器：匿名领取 CK，不再依赖登录 token

- 产品对所有玩家公开，因此游戏账号登录只用于认证游戏身份，不再作为领取 CK 的授权前置。公共认证服务器登录成功不代表反作弊授权；CK 本来就可被任何客户端提取，反作弊依赖服务器签名不可变 release、只读挂载与服务器校验。
- signer 新增 `GET /v1/release/public`（匿名、只读最新 signed release + CK + 300s lease）；原 `/v1/release/current` 仍需 Bearer 可用于私有测试/将来受控渠道。nginx 精确放行 `^/v1/release/(current|public)$` 的 GET；admin/health 仍 404。公网实测 public 200（schema/keyId/43 字符 CK/300s，不打印 CK），current 无 token 401，admin/health 404。
- Rust `fetch_current_release(base, Option<&str>, now)`：有 token 走 current，无 token 默认匿名 public；`begin_readonly` 无内存/环境 token 也可领取。设置页令牌框变为可选私有领取；公开版无需填写，退出登录仍会清除任何已保存的私有令牌。v3 仍受固定 Ed25519 公钥验签、容器哈希、保护清单、只读挂载保护。
- 登录态持久化（DPAPI 等）暂未实现；它仅用于游戏账号便捷登录，不再是 v3 授权边界。若要做，只保存认证凭据用于便捷恢复，不与匿名 CK 领取绑定。
- Rust 21 passed /4 ignored；Node signer 5/5（新增 public 匿名与 revoke 后 public 仍200测试）。最终安装器 89,348,130 字节 SHA-256 `3df1de01478daeb0fd5a4c41c000696aa32075a35e28f629dee8ca2a91489b21`；release 35,936,768 字节 SHA-256 `f2430d89757a8a9cc16e22db0759b55ab558ff3c1f624929c28f5b80a4300aa6`。
