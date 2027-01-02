# ESOV1 2.0 Guard runtime (vendored)

本目录是 ESOV1 2.0 最终发布物中无窗口 Guard 宿主的脱敏运行时副本，供 `PureSurvive_LauncherEsoFPS` 的可选接入使用。

- 来源：已通过审计与修复的 ESOV1 2.0 Guard 宿主发布程序（`Eso.Studio.exe --guard-api`）及必要依赖。
- 保留：运行必需的 EXE/DLL、`.deps.json`、`.runtimeconfig.json`、本地化 TSV、WinFsp/WebView2 原生依赖与许可证。
- 排除：PDB、XML 文档、本地化外其他语言、日志、data、个人路径、配置密钥、签名/登录状态、`.eso` 容器。
- 脱敏：DLL CodeView 记录中的旧构建目录前缀已等长归一化为 `X:\build`；未改动加载代码/IL、类型或协议。分支副本中不保留原工作区路径。
- 完整性：`RUNTIME-SHA256.txt` 列出本目录除自身外所有文件的 SHA-256（包括许可文本）。

该目录不是可独立开启 WPF 界面的完整 Studio 发行包；这里仅用于 Guard API。运行时仍受 `licenses/` 中的原许可约束。*Guard 内核仍是原 .NET/WinFsp 组件，并非把该内核重写为 Rust；本次接入层为 Rust。*
