# GPL-3.0-only 对应源码

本目录保存 vendored `Eso.Core.dll` 与 `Eso.Protocol.dll` 对应的完整 C# 源码和项目文件，来源为 ESO Project 的 ESOV1 2.0 构建（2026-12-27 版本），仅排除了 `bin/obj` 等构建产物；未改变源代码。

- `src/Eso.Core/**`：经典 `.eso` 容器格式、密钥派生、AES-GCM 分块、VFS 索引等。
- `src/Eso.Protocol/**`：宿主/客户端协议和加密帧。
- `Directory.Build.props`：原构建公共属性。

在 Windows x64、.NET SDK 9 环境中，从本目录执行：

```powershell
dotnet build src\Eso.Protocol\Eso.Protocol.csproj -c Release -p:Platform=x64
```

`Eso.Protocol` 引用 `Eso.Core`；NuGet 依赖为 `Konscious.Security.Cryptography.Argon2 1.3.1`。构建产物可再次生成上述两个 GPL 程序集。对应许可全文见上层 `LICENSE-GPL-3.0`，版权为 ESO Project contributors。
