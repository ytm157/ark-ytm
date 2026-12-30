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
- 日常推送和 PR 不触发测试、构建或发布。手动发版时，在最新的 `main` 提交上打 `ark-v` 开头的四段版本标签，前三段须与 `Cargo.toml` 一致，版本须高于 Scoop 已发布版本。例如 `git tag ark-v0.15.2.2`，然后 `git push origin ark-v0.15.2.2`。发布完成前请勿推进 `main`。
- [发布流程](https://github.com/ytm157/ark-ytm/actions/workflows/ark-ytm.yml) 每 6 小时检查上游，也可在 `main` 手动检查。只有上游稳定版升版才自动合并、测试、构建和发布。合并保留本仓库的工作流，出现源码冲突时停止，解决后可再次检查。
- 在只读任务中运行虚拟文件夹测试、生成独立图标并编译。两项均通过后发布带 SHA-256 的 ZIP，并用同一归档的哈希更新 `bucket/ark-ytm.json`。
- 如需本地复现，请在一次性克隆中执行 [工作流](workflows/ark-ytm.yml) 的 Windows 构建步骤。`tools/ark_ytm/brand.py` 会改写构建副本中的品牌资源与应用标识，避免对上游源码做大量永久改动。普通 `cargo build` 保留上游开发版标识。

## 来源与许可

Modified by ytm157, 2026-12-30. Independent fork based on Arke. Not an official upstream distribution. Copyright (C) 2026 Koimsurai. See [LICENSE](../LICENSE), [NOTICE](../NOTICE) and [third-party notices](../THIRD_PARTY_NOTICES.md).
