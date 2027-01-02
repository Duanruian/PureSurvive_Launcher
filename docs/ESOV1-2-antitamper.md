# ESOV1 2.0 反修改接入说明

本分支 `PureSurvive_LauncherEsoFPS` 为 PureSurvive 启动器增加了**可选、默认关闭**的 ESOV1 2.0 反修改挂载。没有启用时，原有下载、完整性校验、Java 参数、联机和更新流程保持原逻辑。

## 支持范围

- 支持：PureSurvive 26.3 / Fabric / Java 25 的直接启动路径。
- 暂不支持：Hope and Despair。该整合包由内嵌 Python `hope.exe` 间接启动 Forge，Java 不是启动器的直接子进程，无法满足 ESOV1 Guard 的父进程校验。即使手工把配置打开，后端也会在启动前明确报错，不会伪造“已保护”。
- 这是文件层反修改，不是反作弊：它通过加密容器、挂载和写回覆盖层约束本机受管文件，不能强制其他玩家、服务器或已绕过的管理员环境，也不检测游戏内行为。

## 运行前置

1. Windows x64 与 WebView2 Runtime（WebView2 是 Windows/Tauri 系统组件，安装包仍带 Loader DLL）。
2. 安装版已内置自包含 .NET 9 Guard 运行时（`esov1/guard` 中约 163 MB 解压文件），不需要系统另装 .NET 9 Desktop Runtime。
3. 安装版已内置官方 WinFsp 2.1.25156 MSI，默认“运行环境”任务用管理员权限安装到 `<安装目录>\esov1\winfsp`；绿色 ZIP 或无管理员安装需自行安装 WinFsp 2.x。驱动必须在 Windows 注册系统服务，不能只靠复制 DLL 生效。
4. 准备一个 ESOV1 2.0 `.eso` 写等级容器。建议用 ESOV1 2.0 Studio 将 PureSurvive 游戏目录/资源打包成容器。容器内容应与 PureSurvive 的受管文件布局一致。
5. 设置环境变量 `ESOV1_WRITE_KEY` 为容器写入密钥。只在启动 PureSurvive 的进程环境中传入，不要写进仓库、前端、配置文件或截图。
6. 放置服务器管理员签发的 `<安装目录>\data\eso\release-pure.signed.json`。启用反修改时强制验证 Ed25519 发布签名、容器 SHA-256/大小、受保护根及文件摘要；无签名、篡改、过期、回放或出现未列入清单的模组/作弊路径即拒绝启动。`mods` 不允许用户写入；详细协议与生产启用前仍需完成的 Guard 只读路径/服务端强制见 [RELEASE-SIGNING.md](RELEASE-SIGNING.md)。

Guard 运行时已随分支放在 `src-tauri/esov1-guard/`，自包含 .NET 发布压缩包放在 `src-tauri/esov1-runtime/win-x64.zip`；`package.ps1` 校验压缩包哈希后解压覆盖到发布目录的 `esov1/guard/` 并生成 `RELEASE-SHA256.txt`。`RUNTIME-SHA256.txt` 记录基础 vendored 快照；`licenses/` 保留原 ESOV1 MIT/GPL 许可、GPL 对应源码、第三方许可及 `VENDORED-COMPONENTS.md` 映射；`prerequisites/` 是官方 WinFsp MSI 与说明。

## 开启方式

1. 给启动器进程设置凭据与可选路径（PowerShell 示例，只影响当前窗口）：

   ```powershell
   $env:ESOV1_WRITE_KEY = '<你的容器写入密钥>'
   $env:ESOV1_CONTAINER_PATH = '<绝对路径>\pure.eso' # 可选：默认在 <安装目录>\data\eso\containers\pure.eso
   .\PureSurvive.exe
   ```

   PowerShell 退出后变量不保留。不要把真实值提交到任何文件。
2. 在 PureSurvive 的「启动器设置」勾选「ESOV1 2.0 反修改」，设置会按整合包保存，下次启动生效。
3. 正常点击「启动游戏」。

### 路径与环境变量

| 名称 | 必需 | 默认/说明 |
|---|---|---|
| `ESOV1_WRITE_KEY` | 启用时必需 | 只读入内存用于 `/v1/session/unlock`；不写前端、日志、配置或游戏进程环境。 |
| `ESOV1_CONTAINER_PATH` | 可选 | 必须绝对路径；默认 `<安装目录>\data\eso\containers\pure.eso`。 |
| `ESOV1_MOUNT_PATH` | 可选 | 必须绝对路径；默认 `<安装目录>\data\eso\mounts\pure`。 |
| `ESOV1_GUARD_DIR` | 可选 | 指定包含 `Eso.Studio.exe` 的 Guard 运行时目录；默认先找发布包 `exe目录/esov1/guard`，开发时回退到 `src-tauri/esov1-guard`。选中的运行时只复制白名单文件到本地缓存。 |

启用后设置页显示的“游戏目录”切换为容器路径所在的目录，方便放/取 `.eso`；挂载期间真实游戏工作目录是 Guard 返回的挂载点。未启用时仍使用原来的普通游戏目录。

## 启动/退出流程

1. 校验 `ESOV1_WRITE_KEY`、容器、宿主运行时；把允许的运行文件复制到 `<安装目录>\data\eso\runtime\guard-<内容指纹>`（版本化缓存，避免升级覆盖正在运行的宿主），排除 `logs/data`、PDB 等状态或调试文件。
2. 以净化后的最小环境启动 `Eso.Studio.exe --guard-api <容器>`；每次启动生成新的 256-bit 随机 `ESO_API_KEY`，只交给本次 Guard 宿主。
3. 用本次 PID、端口、容器规范化路径和 HMAC-SHA256 证明校验 `data/guard-api.json`，然后 `unlock` → `mount`。
4. PureSurvive 原有的下载、哈希预检、解压 Java、启动前校验都在 Guard 的挂载目录执行；游戏文件改动只进入写回覆盖层。
5. Java 启动后取得 PID，立即调用 `guard/allow-client`。父进程必须是已登记的 PureSurvive 当前进程且映像是允许的 `javaw.exe/java.exe`；拒绝时立刻杀游戏并丢弃覆盖层。
6. 游戏正常退出且曾经通过白名单登记：`unmount {save:true}` 写回容器。前置安装/校验/启动失败、登记失败、等待异常或游戏非零退出：强制丢弃（`save:false`）。
7. 无论写回成功与否都尝试关闭 Guard 宿主；`Drop` 保底处理提前返回，默认丢弃未提交改动。`unmount` 不设置启动器侧总超时，大容器由 Guard 自己完成或报错。

PureSurvive 仍保留自己的受管模组/资源白名单与 SHA 校验；ESOV1 是第二层文件写入保护，不替代原有校验、服务器规则或备份。

## 脱敏与秘密边界

- Guard HTTP 客户端仅访问 `127.0.0.1` 且禁用代理；密钥只从环境变量读取。
- `ESOV1_*`、`ESO_API_KEY`、`ESO_WRITE_KEY` 会从 Minecraft 与原 Hope 助手的子进程环境中主动移除，避免 Java/Mod 继承。
- 错误只报告 Guard 操作与响应消息，不包含写密钥、随机 API key、会话令牌、账号 accessToken。
- 分支不包含 ESOV1 的个人工作区、构建日志、令牌、DPAPI 会话、`.eso` 容器或 `.env`。`src-tauri/esov1-guard` 只保留脱敏后运行所需 DLL/JSON/TSV/许可文件，排除 PDB/XML/日志/数据；DLL 的 CodeView 构建路径已等长归一化为 `X:\build`，未改动可执行 IL/协议。
- 原有登录 token 仅用于既有 Java 认证参数；本功能没有新增账号持久化。

## 构建与验证

```powershell
cd src-tauri
cargo test --locked
cargo check --locked
cargo build --release --locked --features custom-protocol
```

测试覆盖：Guard 就绪 HMAC 与 PID/端口/容器校验、运行时缓存白名单与内容指纹升级、游戏子进程环境移除 ESOV1 秘密、偏好设置默认关闭并兼容旧 JSON、Hope 路径明确拒绝、原项目已有白名单测试。本次使用 Rust 1.101.0 验证：`cargo test --locked` **11 passed / 3 ignored**（3 项是上游既有联网/人工 live 测试）、`cargo check --locked` 通过、release 构建通过；`npm ci`、`npm run build` 与 `node --check` 通过。脱敏后的 Guard 宿主运行副本在缺少容器时按预期以退出码 2 返回，证明处理后的程序集可加载。

前端可在仓库根目录执行 `npm ci`、`npm run build`。`package.ps1` 需要先生成 `dist/index.html` 与 `src-tauri/target/release/puresurvive.exe`，之后会把 Guard 运行时复制到 `release/esov1/guard` 并打包。

## 验收边界

本分支已在此环境完成 Rust 单元测试、release 编译、前端构建与 JavaScript 语法检查；自包含 Guard 运行时实测缺容器按预期退出 2。未在目标机器完成真实 WinFsp + 真实 `.eso` 写等级容器 + 完整下载安装 + 游戏退出的端到端验收。发布前请用测试容器确认挂载、写回、拒绝未登记进程、丢弃异常改动，以及内置 WinFsp 已安装/注册；真实凭据不得进入日志或提交。

上游的 `src-tauri/helper/hope.exe` 由 `.gitignore` 排除且不在本分支。本次环境没有 PyInstaller 生成的该助手，验证编译/测试时只在未入库的工作树中放置了占位文件，因此**没有验证 Hope 助手运行，也没有生成最终发布 ZIP**；正式构建仍须按根 README 的说明生成完整助手，再执行 `package.ps1`。
