# ESOV1 Guard 运行时组件与许可映射

本目录是独立只读审计后的 ESOV1 2.0 Guard 发布运行时在 PureSurvive 分支中的受控副本。原始 ESOV1 的路径式双许可说明保留在 `LICENSING.md`；下表是本 vendored 目录中每个二进制与许可、对应源码的明确映射。

| vendored 文件/目录 | 许可 | 说明 / 对应源码 |
|---|---|---|
| `Eso.Core.dll` | **GPL-3.0-only** | 许可全文 `LICENSE-GPL-3.0`；对应源码 `source/src/Eso.Core/` |
| `Eso.Protocol.dll` | **GPL-3.0-only** | 许可全文 `LICENSE-GPL-3.0`；对应源码 `source/src/Eso.Protocol/` |
| `Eso.Guard.dll`、`Eso.Payload.Iso.dll`、`Eso.Payload.Vhd.dll`、`Eso.Runtime.dll`、`Eso.Studio.dll/.exe` 及其 .NET 配置 | **MIT** | 许可全文 `LICENSE`，Copyright (c) 2026 ESO Project contributors |
| `Konscious.Security.Cryptography.Argon2.dll`、`Konscious.Security.Cryptography.Blake2.dll` | **MIT** | `third-party/Konscious.Security.Cryptography.LICENSE.txt`，Keef Aragon |
| `Markdig.dll` 1.6.0 | **BSD-2-Clause** | `third-party/Markdig.LICENSE.txt`，Alexandre Mutel |
| `Microsoft.Web.WebView2.*.dll`、WebView2 Loader | **Microsoft WebView2 SDK 许可** | `third-party/Microsoft.Web.WebView2.LICENSE.txt` 与 `.NOTICE.txt` |
| `WinFsp.Native.dll` 0.1.3-pre.5 | **MIT** | `third-party/WinFsp.Native.LICENSE.txt`，Hu Yao；仅为托管绑定，不是驱动本体 |
| `src-tauri/esov1-runtime/win-x64.zip`（自包含 .NET 运行时，暂存后覆盖进 `esov1/guard`） | **MIT 及其他第三方通知** | `third-party/dotnet-runtime.LICENSE.txt`、`third-party/dotnet-runtime.ThirdPartyNotices.txt`；由 .NET SDK 9 自包含发布生成 |
| `prerequisites/WinFsp-2.1.25156.msi` | **WinFsp GPLv3 + FLOSS exception** | 官方未修改 MSI；`WinFsp-LICENSE.txt`，官方源码/发行页见 `prerequisites/README-WinFsp.md` |

`Eso.Studio.exe` 的编译输出将 MIT 与 GPL 模块链接为同一程序集组合；分发时保留了两套许可、GPL 模块的完整对应源码和构建元数据。`source/README.md` 说明重建方式。Rust 接入层（PureSurvive 仓库源码）使用仓库根 `LICENSE` 的 Apache-2.0，不声称属于 MIT/GPL 的 ESOV1 代码。

本映射是工程整理，不构成法律意见。WinFsp 的 FLOSS exception 有“不得与专有软件混合分发”等条件，而桌面应用也使用 Microsoft WebView2 组件；正式对外发布前，发布方应自行确认适用许可或寻求 WinFsp 商业许可。GPL 源码与版权声明不应被移除。
