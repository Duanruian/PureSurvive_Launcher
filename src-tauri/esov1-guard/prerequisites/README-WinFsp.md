# 内置的 WinFsp 环境

`WinFsp-2.1.25156.msi` 是 WinFsp 官方未修改安装包（SHA-256 `073a70e00f77423e34bed98b86e600def93393ba5822204fac57a29324db9f7a`），用于在离线环境安装 ESOV1 反修改需要的虚拟文件系统驱动。

- 项目/源码：https://github.com/winfsp/winfsp
- 2.1 发布页：https://github.com/winfsp/winfsp/releases/tag/v2.1
- 官方下载：https://github.com/winfsp/winfsp/releases/download/v2.1/winfsp-2.1.25156.msi
- 许可：GPLv3 + FLOSS exception，完整文本见 `../licenses/WinFsp-LICENSE.txt`。
- 必须保留的版权声明：**WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos**。

本 MSI 随安装版放在 `<安装目录>\esov1\guard\prerequisites\WinFsp-2.1.25156.msi`。需要管理员权限才能注册内核驱动；如果本机已安装 WinFsp 则跳过。安装器默认勾选“运行环境”任务，以管理员权限执行官方 MSI，并传入 `INSTALLLEVEL=1000` 与 `INSTALLDIR=<安装目录>\esov1\winfsp`，目标是把程序文件放进应用目录。WinFsp 仍会在 Windows 注册系统服务/驱动（这是驱动工作的必要系统状态，不是普通便携 DLL）。只有安装器成功安装且此前不存在 WinFsp 时才写 `<安装目录>\esov1\.winfsp-installed-by-setup`；卸载器只会在该标记存在时自动卸载 WinFsp，不碰用户原先自行安装的 WinFsp。`/CURRENTUSER` 无管理员模式会跳过驱动并提示；MSI 失败时保留 MSI 供管理员手动重试。
