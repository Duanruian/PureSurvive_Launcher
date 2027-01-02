# PureSurvive 安装程序、内置环境与更新

分支 `PureSurvive_LauncherEsoFPS` 的 Windows x64 安装程序由 `installer\PureSurvive.iss` 定义，使用 Inno Setup 6.7.x 编译。

## 产物与构建

```powershell
# 仓库根目录；先准备真实 helper/hope.exe 并生成前端/Rust 发布物
npm ci
npm run build
cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
.\package.ps1

# 需要 Inno Setup 6.7+；可用 $env:ISCC 指向 ISCC.exe
.\installer\build-installer.ps1
```

输出：

- `artifacts\installer\PureSurvive-Setup-x64.exe`（v3 接线构建 89,323,185 字节，SHA-256 `11942456ebb4ad4f4009692412666d1a3fda8d39fd0399ab6684a3cfac3e1605`）
- `artifacts\installer\PureSurvive-Setup-x64.exe.sha256`
- `release\PureSurvive-Windows-x64.zip` / 仓库根 `PureSurvive-Windows-x64.zip`（绿色包 113,035,376 字节）

`package.ps1` 把 `PureSurvive.exe`、`WebView2Loader.dll`、许可证、脱敏 Guard 基础文件复制到 `release\esov1\guard`，校验并展开 `src-tauri\esov1-runtime\win-x64.zip` 的自包含 .NET 9 运行时，重新生成列出全部发布文件的 `RELEASE-SHA256.txt`，最后打包 ZIP。输出安装器到独立 `artifacts\installer`，不放进 Vite 的 `dist`（否则会被 Tauri 再次嵌入程序）。

## 默认安装位置与内置环境

- **不默认 C 盘**：运行时从 `D:` 到 `Z:` 选第一个本地固定盘（Win32 `DRIVE_FIXED`）根下 `PureSurvive`，当前机器实测 `D:\PureSurvive`。用户可在目录页修改；只有 C 盘的机器默认仍显示不可用的 `D:\PureSurvive`，需要用户自行改到可用路径。
- **默认管理员安装**：`PrivilegesRequired=admin`，因为内置 WinFsp 驱动必须注册服务；安装/更新会有 UAC 提示。`PrivilegesRequiredOverridesAllowed=commandline` 允许 `/CURRENTUSER` 做不装驱动的当前用户安装/更新。
- **自包含 .NET 9 Guard**：`src-tauri\esov1-runtime\win-x64.zip`（283 个文件，解压约 163.7 MB）由原 `Eso.Studio` 工程以 `dotnet publish -r win-x64 --self-contained true -p:Platform=x64 -p:DebugType=None -p:DebugSymbols=false` 生成；发布到 `<安装目录>\esov1\guard`，包含 `coreclr.dll`、WPF/WinForms 等，目标机不用另装 .NET 9 Desktop Runtime。zip 校验值在 `win-x64.zip.sha256`。
- **内置 WinFsp 2.1.25156**：官方未修改 `WinFsp-2.1.25156.msi`（SHA-256 `073a70e00f77423e34bed98b86e600def93393ba5822204fac57a29324db9f7a`）位于 `<安装目录>\esov1\guard\prerequisites`。默认勾选的“运行环境”任务由安装器以 `msiexec /i ... /qn /norestart INSTALLLEVEL=1000 INSTALLDIR="<安装目录>\esov1\winfsp"` 安装到应用目录；WinFsp 仍会注册系统驱动服务，这是内核驱动工作的必要系统状态，不等于纯便携 DLL。
- **WinFsp 的跳过/卸载边界**：已有 HKLM WinFsp `InstallDir` 时跳过，不覆盖用户原安装。只有安装器新装成功才写 `<安装目录>\esov1\.winfsp-installed-by-setup`；卸载器仅在该标记存在时调用该版本 MSI 的卸载，不碰原先自行安装的 WinFsp。`/CURRENTUSER` 非管理员模式会跳过驱动并提示；MSI 失败会显示退出码并保留 MSI 供手动重试。
- **WebView2**：应用仍需要 Windows 的 WebView2 Runtime（通常随 Windows 10/11/Edge 提供），安装包含 `WebView2Loader.dll`，但本次没有内置/离线部署 WebView2 Runtime 固定版本。它是唯一未放进安装目录的系统组件依赖。
- **安装位置**：所选安装目录与正常卸载注册项；可选桌面快捷方式。安装器引擎临时解压可能用系统临时目录，应用持久数据不写 `%APPDATA%` / `%LOCALAPPDATA%`。

## 便携数据布局（不使用 %AppData%）

`tauri.conf.json` 的 `appDirectoriesOverride="./data"` 把 Tauri/WebView2 的配置、缓存、localStorage 指向程序旁 `data`。Rust 统一通过 `storage` 模块使用同一目录，不调用 `app_config_dir`、`app_local_data_dir` 或系统下载目录。

```text
<安装目录>\
  PureSurvive.exe
  WebView2Loader.dll
  .installed                              # 安装版标记，启用原地自动更新
  esov1\.winfsp-installed-by-setup         # 仅安装器新装 WinFsp 时存在
  esov1\winfsp\...                        # 安装器新装 WinFsp 的目标目录
  esov1\guard\
    Eso.Studio.exe / *.dll / coreclr.dll  # 自包含 .NET 9 Guard 运行时
    RELEASE-SHA256.txt                    # 覆盖全部发布文件
    licenses\                             # MIT/GPL/第三方许可与通知
    licenses\source\src\Eso.Core\         # GPL 对应源码
    licenses\source\src\Eso.Protocol\
    prerequisites\WinFsp-2.1.25156.msi     # 官方 MSI 与 README
  data\
    config\pure.json                      # 设置（无密钥）
    config\hope.json
    games\PureSurvive-26.3\
    games\Hope-and-Despair\
    eso\containers\pure.eso               # ESOV1 默认容器（需用户提供）
    eso\mounts\pure\
    eso\runtime\guard-<fingerprint>\      # 版本化 Guard 缓存（仅复制 exe/dll/json/tsv）
    updates\v<version>\                   # 已校验更新包
    EBWebView\...                         # Tauri/WebView2 数据
```

`data` 创建后标记不随卸载删除；安装版更新不会改写。若选择已有旧版 AppData 游戏目录，原用户选择的目录仍保存在设置中。

## 许可与第三方通知（ESOV1 反修改）

- 原始 ESOV1 不是“没有许可”，而是路径式双许可：MIT 为默认；`src/Eso.Core/**`、`src/Eso.Protocol/**`、`driver/**` 为 **GPL-3.0-only**，详见 `licenses/LICENSING.md` 与全文 `LICENSE`、`LICENSE-GPL-3.0`。
- 本轮补齐：GPL 覆盖的 `Eso.Core.dll`、`Eso.Protocol.dll` 对应源码与 csproj/`Directory.Build.props` 在 `licenses/source`；`VENDORED-COMPONENTS.md` 逐文件映射许可；第三方全文/通知在 `licenses/third-party`（Microsoft WebView2、Markdig、Konscious Argon2/Blake2、WinFsp.Native、.NET 自包含运行时）；WinFsp 官方 `License.txt` 在 `licenses/WinFsp-LICENSE.txt`；官方 WinFsp MSI 未修改并附 README。
- 原始工作区中的 ESOV1 Rust 启动器项目 `source\esov1-rs` 现在补有 `LICENSE`（MIT）、`NOTICE.md` 和 README 许可段；Cargo.toml 原有 `license="MIT"` 现在有实际许可文本支撑。该 Rust 服务未打包进本次 PureSurvive 安装器；PureSurvive 的 Rust 接入代码沿用仓库根 Apache-2.0。
- 自包含 .NET 运行时来自官方 SDK 的 `dotnet publish`，并在二进制中把原构建盘符路径等长脱敏；未改 IL。发布目录不含原始工作区盘符路径、机器用户目录或凭据。
- 工程整理不构成法律意见。WinFsp FLOSS exception 有“不得与专有软件混合分发”等条件，应用同时使用 Microsoft WebView2 等第三方组件；正式对外发布前发布方应自行确认许可适用性或取得 WinFsp 商业许可。不要移除 GPL 源码、版权与许可声明。

## 安装、卸载、更新

- 固定 AppId `{9C6B32FA-4BC1-4A8B-9DE7-51B6D8FBAE20}`；覆盖安装保留 `data`，同时替换程序、Guard 自包含运行时、许可、GPL 源码与 WinFsp MSI。`data` 不受更新/卸载影响。
- 交互安装结束默认启动 PureSurvive（除非取消任务/静默）；静默默认不启动，更新器传 `/RELAUNCH=1` 完成后启动。
- 更新器继续校验正式版本、GitHub asset URL、SHA-256；优先 `PureSurvive-Setup-x64.exe`，依次尝试 GitHub、gh-proxy.com、ghfast.top，下载到 `<安装目录>\data\updates\v<latest>\`，`sync_all` 后以 `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /FORCECLOSEAPPLICATIONS /RELAUNCH=1 /DIR=<安装目录>` 启动安装器并退出。仅 ZIP 时也改存到 `data\updates` 并打开文件夹。
- 新安装器为 admin 模式，自动更新会弹 UAC；用户取消 UAC 时启动器已退出，需要手动重新启动/手动运行已校验更新包。`RUN` 锁阻止游戏/安装进行中启动更新。
- Inno Setup 负责安装事务；已校验更新包保留在 `data\updates`，失败可手动重试；没有自动回滚旧版本，可用旧安装包覆盖安装，`data` 仍保留。

## 本次验证

- Inno Setup 6.7.3 实际编译本轮安装器（含 asInvoker Guard 运行时与 v3 启动接线）；hash `11942456ebb4ad4f4009692412666d1a3fda8d39fd0399ab6684a3cfac3e1605`。本轮 release `PureSurvive.exe` 35,938,304 字节，SHA-256 `6e54a14ee0371441cdbf4a39d9a0801849cdc3edd11f8de362ddeed49f2defba`。Rust `20 passed/4 ignored`、Node signer `5/5`；真实 begin_readonly 测试失败于测试容器 Host TLS 握手（未通过）。
- 同安装脚本的紧邻构建用 `/CURRENTUSER /VERYSILENT` 从纯英文路径、不传 `/DIR`：exit 0，落到 `D:\PureSurvive`，`C:\PureSurvive` 不存在；`esov1\guard` **319 个文件**，`coreclr.dll`、`PresentationFramework.dll`、GPL 源码、第三方通知、WinFsp MSI、`RELEASE-SHA256.txt` 全部存在；清单逐条重算 **0 mismatch**。加入验签的最终构建重新编译成功；由于本机检测到已安装的旧实例，未覆盖它重复安装，安装布局与脚本未变。
- 安装后自包含 `Eso.Studio.exe --guard-api <不存在的容器>` 在安装目录直接运行，退出码 **2**（正常缺容器返回）；其同目录带 `coreclr.dll` 与 WindowsDesktop 运行时，目标机不再需要系统安装 .NET 9 Desktop Runtime。当前测试机本身已有系统 .NET 9，因此没有在卸载系统运行时的机器上重复验证。
- WinFsp 跳过逻辑：当前机已存在 WinFsp，`/CURRENTUSER` 测试安装跳过并 **未** 写自装标记；卸载后既有 WinFsp.Launcher 服务仍 Running，原 `C:\Program Files (x86)\WinFsp` 不变。
- 完整功能轮（同为最终代码/包内容的紧邻构建）：实际启动 `PureSurvive.exe` 进程存活，WebView 数据在安装目录 `data\EBWebView`；`%LOCALAPPDATA%\cn.puresurvive.launcher` 条目数 375→375、最大写入时间不变；Roaming 目录未创建。
- 覆盖更新（`/CURRENTUSER` 测试路径）：篡改已装 exe 后安装恢复为 release 哈希；`pure.json` 哈希、存档哨兵、`coreclr.dll`、GPL 源码保留。卸载 exit0，程序/Guard 移除，`data` 保留；预装 WinFsp 未被误删。
- GPL 对应源码 `licenses\source` 用 `dotnet build src\Eso.Protocol\Eso.Protocol.csproj -c Release -p:Platform=x64` 独立重建成功，0 warnings / 0 errors。
- Rust `cargo test --locked`：**11 passed / 3 ignored**（上游既有 live）；`cargo build --release --locked --features custom-protocol`、`node --check main.js`、`rustfmt --check` 通过；自包含运行时 6 个 ESO 程序集 CodeView 构建路径脱敏，最终 release guard 路径扫描 0 命中。
- 在临时中文工作区路径直接运行 Inno 生成的安装器曾启动前退出 1；完全相同字节复制到纯英文目录全部通过。最终交付放在纯英文目录，请从纯英文目录运行。
- 真实 GitHub 尚未发布带本安装器的新 release，在线自动更新走安装器分支需未来上传；本次仅本地验证，不声称已在线更新。

## 仍需真机/正式发布前验收

- 本会话是 **非管理员 Medium token**，当前机又已预装 WinFsp，所以没有真实执行“全新机无 WinFsp → 管理员安装器把驱动装到 `<安装目录>\esov1\winfsp` → 卸载自动移除”的完整路径；已编译、核对官方 MSI、默认任务/管理员/标记/卸载逻辑和跳过已有 WinFsp。正式发布前必须在干净 Windows 上验收该管理员路径，并确认该版本 MSI 对 `INSTALLDIR` 的实际落点。
- 未人工验收 WebView2 页面渲染/登录、真实游戏下载/启动、真实 ESOV1 `.eso` 写回与完整退出；仍需要真实写等级容器与写密钥。
- 安装器未代码签名，SmartScreen 可能提示未知发布者；正式分发前应代码签名。
