# Pumpkin 插件迁移指南

> 本指南是为哪些想要迁移到 Pumpkin 但是苦于没有对应的插件和哪些没有开发能力的服务器管理员提供的临时解决方案，利用 AI Agent 快速迁移到 Pumpkin 的 WIT 接口。

把 Minecraft 插件迁到 Pumpkin，Agent 需要阅读 [AGENTS.md](./AGENTS.md)。规划代码时，按[项目文件结构](./AGENTS.md#项目文件结构)拆分命令、功能和数据库后端，合并多个插件时统一配置和共用逻辑。
如果需要给现有 Rust 插件升级 SDK，可以直接看[迁移示例](docs/plugin-migration.md)和[构建模板](templates/wasm-plugin/README.md)。

本文档示例使用 [Pumpkin 正式版 `0.3.1+26.4.1-26.70`](https://github.com/Pumpkin-MC/Pumpkin/releases/tag/0.3.1%2B26.4.1-26.70) 对应的 Rust SDK，对应 Java 26.4.1（协议 779）和基岩版 1.26.70（协议 2259），插件接口为 `pumpkin:plugin@0.2.1`。


## 如何使用？

将本仓库、原插件源码和目标 Pumpkin 源码放在 Agent 能读取的位置。
需要添加自己的迁移规范并跟进上游更新时，可以先 Fork 本仓库。

请在迁移之前准备好以下资源：

| 需要项目 | 需要提供的信息                                                                            |
| -------- | ----------------------------------------------------------------------------------------- |
| 原版插件 | 原插件的源码路径或仓库、版本、运行平台，以及目标 Pumpkin API 版本。                   |
| 玩家操作 | 给出一条实际命令或一次完整操作，说明成功、无权限及操作取消时玩家会看到什么。              |
| 数据兼容 | 提供旧插件生成的配置、脱敏数据样本和数据库类型。说明切换后是否需要多台服务器同时读写。    |
| 部署方式 | 原插件自带 Web UI 时，注明需要保留的页面操作和前置依赖及部署方法。                        |
| 测试环境 | 提供本地 Pumpkin/Paper 最新版本测试服目录。需要 GUI、粒子或声音时，再提供客户端文件位置。 |

### 可直接给 Agent 使用的提示词模板

> 请按本仓库的 AGENTS.md，将〈原插件路径及版本〉迁移到〈目标 Pumpkin 版本〉。
> 本地测试服位于〈Paper 目录〉和〈Pumpkin 目录〉，需要兼容〈数据库〉。
> 请先检查服务端支持的插件接口、项目的 SDK 和构建流程。

> 请以一条原插件的命令或交互为起点，核对权限、事件取消和数据读写，在旧数据副本上验证升级与回滚。若需要第三方插件，请说明用途、是否必需及缺失时的影响，由我确认后再采用。


## 使用 Pumpkin 官方技能

这些技能用于开发和维护 Pumpkin 服务端，本 Agent 指南仅作为辅助使用这些技能。
点击技能名可查看本仓库当前引用的官方 `SKILL.md`。

<!-- pumpkin-skills:start -->

| 官方技能 | 中文说明 |
| --- | --- |
| [`$pumpkin-contributing`](https://github.com/Pumpkin-MC/Pumpkin/blob/3b66305cba108afc7b260db602798038ad6d7612/.agents/skills/pumpkin-contributing/SKILL.md) | 在 Pumpkin 服务端仓库开始任何任务前先读。了解如何核对原版行为、复用现有接口，以及提交前要做哪些测试和自查。 |
| [`$pumpkin-block-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/3b66305cba108afc7b260db602798038ad6d7612/.agents/skills/pumpkin-block-parity/SKILL.md) | 核对方块能否放置、失去支撑后是否掉落，以及方块形状、相邻方块、红石信号和方块实体如何更新。 |
| [`$pumpkin-item-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/3b66305cba108afc7b260db602798038ad6d7612/.agents/skills/pumpkin-item-parity/SKILL.md) | 区分对空、对方块和对实体使用物品的流程，检查冷却、消耗、耐久、数据组件和发射器行为。 |
| [`$pumpkin-mob-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/3b66305cba108afc7b260db602798038ad6d7612/.agents/skills/pumpkin-mob-parity/SKILL.md) | 按原版行为分阶段实现生物。用跟踪清单记录差异，核对 AI 目标、寻路和每刻更新顺序，再逐项验证。 |

<!-- pumpkin-skills:end -->

### 获取与同步 Pumpkin 官方技能

本仓库通过 Git 子模块引用 [Pumpkin 官方技能](https://github.com/Pumpkin-MC/Pumpkin/tree/master/.agents/skills)。克隆时加上 `--recurse-submodules`，或在已有仓库根目录执行以下命令。

```sh
git submodule update --init -- .agents/skills/.pumpkin
```

初始化后，Agent 可通过 `.agents/skills/` 下的符号链接读取官方技能。如果系统不支持符号链接，可直接读取 `.agents/skills/.pumpkin/.agents/skills/` 下的技能。

[Sync Pumpkin skills](.github/workflows/sync-pumpkin-skills.yml) 每天北京时间 04:17 检查官方 `master` 的 `.agents/skills/`，也可在 GitHub Actions 手动运行。
工作流根据包含 `SKILL.md` 的目录更新符号链接和上表，有变化时一并推送到 `main`。遇到重名时保留本地技能。

中文说明在[列表生成脚本](.github/scripts/update-pumpkin-skills.py)中维护。新技能尚未补译时，表格会先显示官方原文。


## 世界生成、结构放置与资源导入

只有迁移现有资源时才需要准备相应的建筑包或插件数据副本。

| 技能 | 适用场景 |
| --- | --- |
| [`$pumpkin-worldgen`](.agents/skills/pumpkin-worldgen/SKILL.md) | 保留原地形并在新区块添加建筑，或创建独立地牢世界。附带跨四个区块的 [Rust 主组件](.agents/skills/pumpkin-worldgen/assets/seam_plugin.rs)和 [worker](.agents/skills/pumpkin-worldgen/assets/seam_worker.rs)。 |
| [`$pumpkin-structure-placement`](.agents/skills/pumpkin-structure-placement/SKILL.md) | 区分原版结构、模板粘贴和已有世界的分批写入，检查方向、边界、箱子和生物。[方块状态校验示例](.agents/skills/pumpkin-structure-placement/assets/palette.rs) |
| [`$pumpkin-structure-import`](.agents/skills/pumpkin-structure-import/SKILL.md) | [清点和导出](.agents/skills/pumpkin-structure-import/scripts/extract_content.py)建筑资源，核对 Sponge 剪贴板、战利品表、刷怪标记和 WFC 地牢房间。 |

> 请用 `$pumpkin-structure-import` 清点这份建筑包，列出只能手动放置的建筑和缺失的依赖。
> 用 `$pumpkin-structure-placement` 在测试世界验证朝向和箱子，再用 `$pumpkin-worldgen` 让符合条件的建筑出现在新区块。保留已有存档，不补建旧区块。


## 玩家皮肤、头颅与 NPC 迁移

支持技能的工具可用下列名称调用，其他工具直接读取链接中的文件。

- [`pumpkin-skin-source`](.agents/skills/pumpkin-skin-source/SKILL.md) 识别在线玩家、正版账号、外置登录和固定纹理等来源。[Rust 纹理示例](.agents/skills/pumpkin-skin-source/assets/skin_source.rs)
- [`pumpkin-player-head`](.agents/skills/pumpkin-player-head/SKILL.md) 将纹理用于头颅物品，迁移已放置的头颅。[Rust 头颅示例](.agents/skills/pumpkin-player-head/assets/player_head.rs)
- [`pumpkin-npc-appearance`](.agents/skills/pumpkin-npc-appearance/SKILL.md) 区分全身玩家模型、宠物展示和装备，检查换肤与实体清理。


### 宠物插件迁移示例

> 用 `pumpkin-skin-source`、`pumpkin-player-head` 和 `pumpkin-npc-appearance` 技能迁移宠物插件。
> 菜单或宠物皮肤等沿用旧配置，跟在玩家身边的宠物显示主人在服里的皮肤。
>
> 先看看目标版本的 Wasm 接口能做哪些事，列出一份功能完整性对应的列表，再写出用两个客户端测试的方法。


## 迁移后怎么测试

1. **启动插件**：加载成功后逐个测试功能、命令、权限、事件取消和出错时的处理。

2. **数据兼容**：新配置可用项目常用的格式，如 Rust 的 TOML。遇到共用数据库时，用旧插件读回新插件改过的数据。一次性导入时，重复执行一次，检查有没有重复记录。

3. **安装说明**：写明支持的版本、依赖、安装位置和一条能看出插件是否正常工作的命令。详细用法、权限和配置放在项目的 `docs/` 里。


## 文件驱动的插件翻译

[插件语言库与接入示例](templates/plugin-i18n/README.md) 可复制到 Rust Wasm 或 Native 插件。插件自动打包 `lang/*.json`，启动时只补缺失文件。服主可用 [fallbacks.toml](templates/plugin-i18n/lang/fallbacks.toml) 设置控制台语言、语言族回退和主题色。翻译文本按接收者客户端设置语言选择，重载校验失败会保留原有语言表。


## 构建与发布/商店更新

仓库提供面向 Rust `wasm32-wasip3` 和 Pumpkin Wasm API `0.2.1` 的 GitHub Actions 模板。
接入后，每次分支推送以最后一个提交生成 Nightly 预发布版，正式版由维护者手动运行 `Releases` 发布。

需要上传 Pumpkin Market 时，由维护者在该流程中明确勾选，上传使用对应 GitHub 正式版的原始附件。
复制方法、本地构建命令和商店配置见[模板使用说明](templates/wasm-plugin/README.md)。
