# PureSurvive 安装程序与更新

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

- `artifacts\installer\PureSurvive-Setup-x64.exe`
- `artifacts\installer\PureSurvive-Setup-x64.exe.sha256`
- `release\PureSurvive-Windows-x64.zip`（绿色包，仍由 `package.ps1` 生成）

`package.ps1` 会把 `PureSurvive.exe`、`WebView2Loader.dll`、`minecraft-launcher-lib-LICENSE.txt`、更新后的 `esov1\guard\...` 与许可放进 `release`。`build-installer.ps1` 从当前版本号传入 `AppVersion`，并把安装器与 SHA-256 放到 `artifacts\installer`。该目录与 Vite 的 `dist` 完全分开：Tauri 会把 `dist` 全部嵌入程序，若把安装器放进 `dist` 会导致安装器被再次嵌入自身。

## 默认安装位置

- **不默认 C 盘**：安装器在运行时从 `D:` 到 `Z:` 选择第一个本地固定磁盘（Win32 `DRIVE_FIXED`），默认目录为该磁盘根下的 `PureSurvive`，例如 `D:\PureSurvive`。
- 目录页仍允许用户修改；若机器只有一个固定盘 C，默认值仍是显式的 `D:\PureSurvive`，此时用户必须自行选择可用路径。
- 使用 `PrivilegesRequired=lowest` 的当前用户安装模式，不要求管理员，不写入 Program Files。
- 安装器只写入所选安装目录与正常的卸载注册项/可选桌面快捷方式；不创建开始菜单快捷方式。安装引擎自身解压可能使用 Windows 临时目录，但应用持久数据不放在 `%APPDATA%` / `%LOCALAPPDATA%`。

## 便携数据布局（不使用 %AppData%）

`tauri.conf.json` 的 `appDirectoriesOverride="./data"` 把 Tauri/WebView2 的配置、缓存、localStorage 指向程序旁的 `data`。Rust 代码也统一通过 `storage` 模块使用同一目录，不调用 `app_config_dir`、`app_local_data_dir` 或系统下载目录。

```text
<安装目录>\
  PureSurvive.exe
  WebView2Loader.dll
  .installed                         # 安装版标记，启用原地自动更新
  esov1\guard\...                    # 脱敏 ESOV1 2.0 Guard 运行时与许可证
  data\
    config\pure.json                 # 设置（无密钥）
    config\hope.json
    games\PureSurvive-26.3\          # 默认游戏目录
    games\Hope-and-Despair\
    eso\containers\pure.eso          # ESOV1 默认容器位置（需用户提供）
    eso\mounts\pure\                 # Guard 挂载点
    eso\runtime\guard-<fingerprint>\ # 版本化 Guard 缓存
    updates\v<version>\              # 已校验更新包
    EBWebView\...                    # Tauri/WebView2 数据（由 override 放在这里）
```

`data` 在安装时创建并标记为不随卸载删除。安装版更新不会改写它。若选择已有的旧版 AppData 游戏目录，原用户选择的目录仍保存在设置中，不会被偷换成新路径。

## 安装、卸载、更新

- 安装器使用固定 AppId `{9C6B32FA-4BC1-4A8B-9DE7-51B6D8FBAE20}` 和稳定的 `esov1\guard` 布局。新安装包覆盖旧程序文件；`data` 不属于安装文件，更新/卸载不移除。
- 交互安装结束时默认启动 PureSurvive；静默安装默认不启动，更新器会传 `/RELAUNCH=1` 在完成后重新打开。
- 设置页的“检查启动器更新”继续校验正式版本标签、GitHub 发布资产 URL、SHA-256 和版本比较。
- 发布同时上传 `PureSurvive-Setup-x64.exe` 与 `PureSurvive-Windows-x64.zip` 时，更新器优先选安装器。它依次尝试 GitHub、gh-proxy.com、ghfast.top，把下载写到 `<安装目录>\data\updates\v<latest>\`，校验 SHA-256，保存并 `sync_all`，再以
  `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /FORCECLOSEAPPLICATIONS /RELAUNCH=1 /DIR=<安装目录>` 启动新安装器。
- 启动器使用 `RUN` 运行锁拒绝在游戏/安装进行时启动更新；更新器通知 Tauri 退出，Inno Setup 完成覆盖并在静默完成后重新启动。仅发布 ZIP 时保持原流程，但下载目录也改到 `data\updates`，不再使用系统“下载”目录。
- 安装前若用户选择了不可写或错误目录，安装器/应用会失败提示；程序必须位于可写的非只读目录。
- Inno Setup 负责安装事务；已验证的更新包保留在 `data\updates`，如果自动安装失败，可手动运行该文件重试。没有自动降级到旧程序版本的机制，需要时可用旧安装包覆盖安装，`data` 仍保留。

## 本次验证

- Inno Setup 6.7.3 `ISCC.exe` 实际编译成功，最终安装器 28,381,181 字节，SHA-256 `60015b10b1976646488751a55bc379957701ebfa3fe009fc3063a7657fdddee7`。安装器输出在 `artifacts\installer`，与 Vite `dist` 隔离；最终 release 程序 35,408,896 字节（未把安装器再嵌入自身）。
- 全新静默安装不传 `/DIR`：实际落到默认 `D:\PureSurvive`，`C:\PureSurvive` 不存在；程序哈希与 `release\PureSurvive.exe` 一致，Guard 运行时、`.installed` 标记、`data`、许可证与卸载器均存在。
- 从安装目录真实启动 `PureSurvive.exe`：进程运行，生成 `D:\PureSurvive\data\EBWebView`；`%LOCALAPPDATA%\cn.puresurvive.launcher` 在运行前后条目数 375 与最大写入时间完全不变，`%APPDATA%\cn.puresurvive.launcher` 不存在。证明本版本的 WebView/应用数据已离开 AppData。
- 覆盖更新：把已安装 exe 追加垃圾字节模拟旧损坏版本，再运行同一固定 AppId 的安装器（带 `/CLOSEAPPLICATIONS /FORCECLOSEAPPLICATIONS /RELAUNCH=1 /DIR=D:\PureSurvive`）；退出码 0，exe 哈希恢复为发布哈希，日志出现 Run entry 启动 `D:\PureSurvive\PureSurvive.exe` 且观察到新进程。更新后 `data\games\...\level.dat` 与 `data\updates\...\keep.txt` 保留；第二次不带 `/RELAUNCH` 的覆盖更新中，受支持的 `pure.json`（`antitamper:true`）SHA-256 完全不变。说明：应用自己启动时会把含未知字段的旧设置重写成已知字段，这不是安装器改写 data。
- 卸载：`unins000.exe /VERYSILENT` 退出码 0，exe/Guard/卸载器与卸载注册项移除，`data\config`、存档哨兵与更新哨兵全部保留。
- Rust 单元测试共 **11 passed / 3 ignored**（忽略项为上游既有 live 测试），覆盖更新资产选择（优先安装器、校验 SHA/URL、缺摘要 fail-closed）、版本/标签、安装标记与便携目录布局；`cargo check --locked` 与 release 构建通过，`node --check` 与前端 `npm run build` 通过。
- 在临时中文工作区路径直接运行生成的安装器曾出现启动前退出 1；将完全相同的字节复制到纯英文目录后安装/更新/卸载全部通过。因此交付件放在纯英文路径；请从该路径运行或复制到纯英文目录后再安装。安装目标目录和/或数据目录可含中文，未把源安装器放在非 ASCII 路径作为支持场景。
- 真实 GitHub 上尚需维护者发布带 `PureSurvive-Setup-x64.exe` 的新版本，在线自动更新才会走安装器分支；本分支的安装/覆盖与更新选择逻辑用本地构建包/单元测试验收。

## 仍需真机验收

已真实启动进程并验证 WebView2 数据目录落到安装目录，但未人工验收页面渲染/登录、真实游戏下载/启动、ESOV1 容器写回；需要目标机器上的 WebView2、WinFsp 2.x、.NET 9 Desktop Runtime、真实 `.eso` 与写密钥。安装程序未签名，Windows SmartScreen 可能提示未知发布者；正式分发前应对安装器做代码签名。
