# PureSurvive 启动器

**[下载 Windows x64 最新正式版](https://github.com/Duanruian/PureSurvive_Launcher/releases/latest/download/PureSurvive-Windows-x64.zip)**。安装程序构建为 `PureSurvive-Setup-x64.exe`，发布正式版时与 ZIP 一并上传。

启动时后台检查本仓库的 GitHub Releases，也可以在「启动器设置」中手动检查。新版发布后优先使用 GitHub，失败时依次尝试 gh-proxy.com 和 ghfast.top，并按 GitHub API 返回的 SHA-256 校验。版本标签须为 `v主版本.次版本.补丁号`。发布版同时提供 `PureSurvive-Setup-x64.exe` 时，安装版会把更新下载到 `<安装目录>\data\updates`，校验后静默覆盖安装并自动重新打开，设置/游戏数据保留；只有 ZIP 时仍下载到该目录并打开，由用户退出、解压新版后运行。

Windows x64 / WebView2 / Tauri 2。安装包默认安装到第一个可用的非 C 盘固定磁盘（例如 `D:\PureSurvive`），不写入 `%APPDATA%` / `%LOCALAPPDATA%`。解压绿色包时保留 `PureSurvive.exe` 与 `WebView2Loader.dll` 在同一目录。首次显示 Logo 和登录窗，后续启动直接弹出登录窗。可关闭登录窗配置模组，启动游戏必须登录。登录仅保留在当前进程。设置、WebView 数据、游戏和更新全部放在 `<安装目录>\data`；PureSurvive 26.3 默认游戏数据在 `<安装目录>\data\games\PureSurvive-26.3`。

`back.mp4` 为原片，`dingzhi.mp4` 和 `poster.jpg` 为随应用编译的视频和首帧。修改后重新构建。开发使用 `npm ci` 和 `npm run tauri dev`。发布可运行 `npm run build` 后执行 `cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml`，GNU 工具链须同时分发对应的 WebView2Loader.dll。若 GNU 链接器不支持中文路径，可用指向 Rust 工具链的纯英文目录联接设置 RUSTFLAGS 的 --sysroot。

## 账号和设置

「下载线程数」滑条在两个整合包之间共用，范围 1–512，默认 16，自动保存，下次启动游戏时生效。控制模组、依赖和游戏资源等多文件批量下载的并发上限。单个整合包和启动器更新 ZIP 不拆分。建议 8–32，过高可能触发下载源限流或增加系统负载。

登录框中的「注册统一通行证」在系统浏览器打开 PureSurvive 注册页。完成注册和角色绑定后返回启动器登录。

先选择整合包，再打开设置。内存滑条范围 2–16 GB。Java、游戏目录和内存按整合包单独保存。默认自动安装 Java；也可以选择可信的 Windows x64 Java 安装目录中的 `bin/java.exe` 或 `javaw.exe`（PureSurvive 25，Hope and Despair 17）。自定义游戏目录请选择空文件夹或此前由同一整合包创建的目录。切换目录不会迁移或删除旧存档，可恢复默认路径。

## Hope and Despair

选择侧栏的整合包，登录后启动。使用 Minecraft 1.20.1、Forge 47.4.13 和独立 Java 17，默认内存 6 GB。每次启动查询 `Duanruian/Hope_and_despair` 最新正式版的 `.mrpack`；GitHub API 不可用时使用缓存的发行信息，首次使用内置 v19.4.159。文件下载依次尝试 GitHub、gh-proxy.com、ghfast.top，核对 SHA-256；Modrinth 依赖失败时尝试 MCIM 并校验 SHA-512。版本依赖发生变化需更新启动器。

设置中的游戏目录打开 `<安装目录>\data\games\Hope-and-Despair`。每个发行包位于 `instances/<SHA-256>`，升级保留旧实例，存档不会自动迁移。先备份，再复制兼容的 `saves`。安装错误查看 `hope.log`。

重新编译前以 Windows x64 Python 3.14 执行：

```powershell
py -m pip install minecraft-launcher-lib==8.0 pyinstaller==6.22.3
py -m PyInstaller --onefile --copy-metadata minecraft-launcher-lib --distpath src-tauri/helper hope.py
```

再构建前端、Rust 和 `package.ps1`。安装助手嵌入 exe，玩家无需 Python。可在空目录执行 `hope.exe --install-only` 验证安装。

## P2P 联机

打开联机面板后自动监听 Minecraft Java 的 UDP 组播（224.0.2.60:4445）。仅有一个本机世界时自动填入端口；多个本机世界可手选。其他设备的世界可复制局域网地址，不能直接代为开房。若防火墙或网络阻止广播，可手动输入端口。

点击「−」最小化到侧栏，等待和直连不会中断。点击侧栏 P2P 恢复。成员列表显示两端启动器共享的角色名，未登录时显示临时访客名，旧版客户端可能只显示访客。名称由对端提供，未进行身份验证；加入房间不表示已进入游戏世界。

双方保持启动器开启，使用相同版本。PureSurvive 在设置里勾选「启动时进入主菜单」。房主开启单人世界，按 Esc → 对局域网开放，把游戏给出的端口填入 P2P 联机窗口。仅把 5 分钟有效的 16 位房间码发给一名可信好友。好友加入后在多人游戏 → 直接连接输入窗口显示的 `127.0.0.1:端口`。关闭弹窗仍保持连接，结束时点击「结束联机」。直连双方可见彼此 IP。UDP 受限或对称 NAT 可能连接失败，没有 TURN 转发。

Java 21+ 服务源码和 systemd 单元位于 `backend/`。服务器工作目录 `/opt/hope-signal`，服务名 `hope-signal`，只使用 TCP 11451 处理 HTTPS 信令；房间保存在内存。更新 Java 代码后在工作目录用 `/opt/java/jdk-25/bin/javac Signal.java` 编译并 `systemctl restart hope-signal`。私钥库 `signal.p12` 和 `store.pass` 只保存在服务器，客户端内置对应公钥证书 `src-tauri/signal.der`。换证须同步更新客户端。`node tests/peer.cjs` 可用两个本机 WebView2 实例验证信令和 TCP 回环，需安装 promo 的 playwright-core。

## PureSurvive 版本与完整性

固定 Minecraft 26.3、Fabric Loader 0.20.1、Java 25。`src-tauri/files.json` 编译进程序。BMCLAPI 提供客户端、库、资源、Fabric、authlib-injector；清华 TUNA 提供 JRE；MCIM 提供模组和光影。统一通行证认证直接连接 auth.mc-user.com:233。仅通过镜像地址请求下载，允许镜像服务的 HTTPS 重定向，无主动官方源回退。

更新前审阅 `mc.json`、`fabric.json`、`lock.cjs`。`node lock.cjs` 会重新选择 26.3 模组版本，请人工检查依赖、来源、哈希、兼容性和授权后再编译。运行 `cargo test --release --features custom-protocol --manifest-path src-tauri/Cargo.toml -- --include-ignored` 测试白名单与联网下载（含 Iris、Sodium 和资源抽样）。

启动前阻止额外模组、资源包、光影包及已修改的受管模组。取消勾选会在下次启动移除对应的校验通过的文件。Iris 附带 Complementary Reimagined，需在游戏中选择。客户端无法强制所有玩家使用本启动器，也不检测游戏内行为。Xaero 小地图为标准版，请在服务器侧按服规配置雷达、洞穴地图等限制和反作弊。

## ESOV1 2.0 反修改（可选，默认关闭）

PureSurvive 26.3 的「启动器设置」新增「ESOV1 2.0 反修改」开关。启用后，既有安装/校验/启动流程改在 ESOV1 Guard 挂载目录执行：启动前解锁并挂载 `.eso` 容器，游戏进程登记白名单，正常退出才写回；失败、异常退出或未登记时丢弃覆盖层。`ESOV1_WRITE_KEY` 只从进程环境读取，不进入前端/配置/日志，也不传给游戏子进程。Guard 运行时随发布包中的 `esov1/guard` 分发；安装版内置自包含 .NET 9 Guard 运行时（含 WindowsDesktop），无需系统另装 .NET 9。

安装器还内置官方 WinFsp 2.1.25156 MSI；默认勾选的“运行环境”任务以管理员权限把驱动装到 `<安装目录>\esov1\winfsp`（驱动注册为系统服务）。使用 `/CURRENTUSER` 或取消该任务时不会装驱动，需另行安装 WinFsp。仍需要真实 ESOV1 2.0 写等级容器与写密钥。当前仅支持 PureSurvive（Fabric）直接启动；Hope and Despair 由 Python 助手间接启动，不在本分支保护范围。完整配置、安全边界、验证结果与真机验收项见 [ESOV1 2.0 接入说明](docs/ESOV1-2-antitamper.md)。

许可：ESOV1 原始工程为路径式双许可，默认 MIT；`Eso.Core`、`Eso.Protocol` 为 GPL-3.0-only，`Eso.Protocol` 依赖 `Eso.Core`。本分支随 `esov1/guard/licenses` 附了 MIT/GPL 全文、GPL 对应源码 `licenses/source`、第三方通知（Markdig、Konscious、WebView2、WinFsp.Native、WinFsp、.NET）及组件映射 `VENDORED-COMPONENTS.md`。Rust 启动器自身是 MIT（`esov1-rs/LICENSE`）；PureSurvive 的 Rust 接入层沿用仓库根 Apache-2.0。WinFsp 的 FLOSS exception 条件与 WebView2 等组件混用的法律边界见组件映射，正式发布前请自行做法律审查。

反修改启动还强制校验服务器 Ed25519 签名发布清单（`data\eso\release-pure.signed.json`）：受保护路径必须与签名清单精确一致，`mods` 不允许用户新增/替换/修改，容器 `SHA-256`/大小也必须匹配；未签名、错密钥、过期、被篡改或序号回放均失败关闭。服务器私钥只在隔离 signer 服务中，客户端只固定公钥。协议、管理流程和当前边界见 [服务器签名发布清单](docs/RELEASE-SIGNING.md)。

## 安装程序、路径与更新

安装脚本位于 `installer\PureSurvive.iss`，构建入口 `installer\build-installer.ps1`（需要 Inno Setup 6.7+ 与已执行 `package.ps1` 的完整 `release\`）。输出为 `artifacts\installer\PureSurvive-Setup-x64.exe` 与同名 `.sha256`（独立于 Vite 的 `dist` 前端目录，避免被再次嵌入）。

- 安装界面为简体中文，默认选择从 D 开始的首个本地固定磁盘的 `PureSurvive` 目录，不使用系统盘 C 作为默认值；因默认安装 WinFsp 驱动，安装/更新会弹出 UAC，使用 `/CURRENTUSER` 可进行不安装驱动的当前用户安装。
- 安装器使用固定 AppId，安装版带 `.installed` 标记；后续安装包可原位覆盖程序与 Guard 运行时，保留 `data`，卸载也不会删除 `data`。
- 安装、设置、游戏、容器/Guard 缓存、更新包、Guard 自包含运行时、许可与对应源码均在安装目录下，应用持久数据不读写 `%APPDATA%` / `%LOCALAPPDATA%`。请不要把程序放到只读目录。
- `package.ps1` 生成绿色 ZIP；`build-installer.ps1` 生成安装程序。发布新版本时请同时上传 `PureSurvive-Setup-x64.exe` 和 `PureSurvive-Windows-x64.zip`；GitHub 的 SHA-256 digest 是自动更新校验依据。

完整安装/更新/验证说明见 [安装与更新说明](docs/INSTALLER.md)。
