<p align="center"><img src="../tools/ark_ytm/icon.svg" width="80" alt="ark-ytm"></p>

# ark-ytm

基于 [Arke](https://github.com/Koimsurai/Arke) 的非官方 Windows x64 文件管理器。新增[虚拟文件夹](../docs/virtual-folders.zh-CN.md)，同一原件可放入多个目录，分别设置别名。在应用中移动、重命名原件时，引用随之更新。

## 使用 Scoop 安装

```powershell
scoop bucket add ark-ytm https://github.com/ytm157/ark-ytm.git
scoop install ark-ytm/ark-ytm
```

更新前请退出 ark-ytm，再执行以下命令。

```powershell
scoop update
scoop update ark-ytm
```

也可下载 [GitHub Releases](https://github.com/ytm157/ark-ytm/releases/latest) 的 x64 压缩包。解压后运行 `ark-ytm.exe`，保留同目录的 `portable` 标记。程序使用自己的图标、应用 ID 和配置目录。Scoop 默认在 `persist\ark-ytm\data` 下保留配置和虚拟文件夹，更新由 Scoop 管理。旧版配置不会自动导入。

如需接管文件夹和 `Win+E`，请在首次安装前将配置放在 `%APPDATA%\ark-ytm\settings.json`。检测到这份配置且不存在 Scoop 的 `persist\ark-ytm\data` 时，用户级安装和更新会使用常规模式。已有便携数据优先保留。

## 版本与构建

- 例如 `0.15.2.1` 基于上游稳定版 `v0.15.2`，最后一段是该版本下本项目的发布序号，从 1 开始。发布失败时序号可能跳过。
- 普通分支推送和 PR 不触发 ark-ytm 发布流程。手动发版时，在最新的 `main` 提交上打 `ark-v` 开头的四段版本标签，前三段须与 `Cargo.toml` 一致，版本须高于 Scoop 已发布版本。例如 `git tag ark-v0.15.2.2`，然后 `git push origin ark-v0.15.2.2`。发布完成前请勿推进 `main`。
- [发布流程](https://github.com/ytm157/ark-ytm/actions/workflows/ark-ytm.yml) 每 6 小时检查上游，也可在 `main` 手动检查。只有上游稳定版升版才自动合并、测试、构建和发布。合并保留本仓库的工作流，出现源码冲突时停止，解决后可再次检查。
- 测试和发布都在构建副本中运行品牌脚本并生成图标。发布前检查 Windows 标识、虚拟文件夹、命令行版本、EXE 图标和界面图片。

## 本地构建

在 Windows x64 上准备 Git、Python 3.10+、项目固定的 Rust 工具链、MSVC 和 Windows SDK。进入仓库后运行以下命令。

```powershell
python tools/ark_ytm/build.py
.\target\debug\ark-ytm.exe
```

使用 `--test` 同时验证 Windows 集成和虚拟文件夹，使用 `--release` 生成优化版。设置了 `CARGO_TARGET_DIR` 时，输出在该目录下。构建脚本会复制当前工作区的本地修改，在临时目录里运行 [品牌脚本](../tools/ark_ytm/brand.py)，并复用 Cargo 缓存。直接在上游源码树执行 `cargo build` 会绕过这些步骤。

**从旧版升级**　新版本的索引服务和 Windows 凭据与上游分开。此前保存到 `Arke:` 的密码不会自动导入或删除，请按需重新保存。使用过旧版索引服务的用户可在设置中开启独立的 ark-ytm 服务。原版服务保持原状。

## 来源与许可

Modified by ytm157, 2026-12-30. Independent fork based on Arke. Not an official upstream distribution. Copyright (C) 2026 Koimsurai. See [LICENSE](../LICENSE), [NOTICE](../NOTICE) and [third-party notices](../THIRD_PARTY_NOTICES.md).
