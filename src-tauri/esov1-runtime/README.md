# 自包含 ESOV1 .NET 9 Guard 运行时（win-x64）

`win-x64.zip` 由 ESOV1 2.0 的 `Eso.Studio` 工程以如下方式发布后打包：

```powershell
dotnet publish src\Eso.Studio\Eso.Studio.csproj -c Release -r win-x64 --self-contained true -p:Platform=x64 -p:DebugType=None -p:DebugSymbols=false -o <staging>
```

它将 .NET 9、WindowsDesktop WPF/WinForms 与 Guard 程序集全部放在安装目录的 `esov1\guard`，目标机器不再需要系统安装 .NET 9 Desktop Runtime。发布生成的 6 个 ESO 程序集里 CodeView 的旧构建目录前缀已等长脱敏为 `X:\build`，未修改 IL 或协议。

- 文件数：283；解压后约 163.7 MB；压缩包约 70.6 MB。
- `.sha256` 固定压缩包哈希；`package.ps1` 在解压前验证，解压后检查 `coreclr.dll` 并生成最终 `RELEASE-SHA256.txt`。
- .NET 运行时许可与第三方通知见 `../esov1-guard/licenses/third-party/dotnet-runtime.*`；Guard 组件/第三方许可映射见 `../esov1-guard/licenses/VENDORED-COMPONENTS.md`。
