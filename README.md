# Pumpkin 插件迁移指南

把 Minecraft 插件迁到 Pumpkin，先看 [AGENTS.md](./AGENTS.md)。给现有 Rust 插件升级 SDK，可以直接看[迁移示例](docs/plugin-migration.md)和[构建模板](templates/wasm-plugin/README.md)。

示例使用 [Pumpkin `7e06dabc2`](https://github.com/Pumpkin-MC/Pumpkin/tree/7e06dabc2)，对应 Java 26.4.1（协议 779）和基岩版 1.26.70（协议 2259）。Rust SDK 为 `0.3.1+26.4.1-26.70`，插件接口为 `pumpkin:plugin@0.2.1`。示例按 Git 提交固定 SDK。若使用其他服务端构建，先核对其接口和锁文件。

## 如何使用？

将本仓库、原插件源码和目标 Pumpkin 源码放在 Agent 能读取的位置。
需要添加自己的迁移规范并跟进上游更新时，可以先 Fork 本仓库。
迁移前准备好以下信息。

| 项目 | 需要提供的信息 |
| --- | --- |
| 原版插件 | 原插件的源码路径或仓库、版本、运行平台，以及目标 Pumpkin 的版本或提交。 |
| 玩家操作 | 给出一条实际命令或一次完整操作，说明成功、无权限及操作取消时玩家会看到什么。 |
| 数据兼容 | 提供旧插件生成的配置、脱敏数据样本和数据库类型。说明切换后是否需要多台服务器同时读写。 |
| 部署方式 | 原插件自带 Web UI 时，注明需要保留的页面操作和前置依赖及部署方法。 |
| 测试环境 | 提供本地 Pumpkin/Paper 最新版本测试服目录。需要 GUI、粒子或声音时，再提供客户端位置。 |

### 可直接使用的提示词

> 请按本仓库的 AGENTS.md，将〈原插件路径及版本〉迁移到〈目标 Pumpkin 版本〉。本地测试服位于〈Paper 目录〉和〈Pumpkin 目录〉，需要兼容〈数据库〉。请先检查服务端支持的插件接口、项目锁定的 SDK 和现有构建流程。
>
> 请以一条原插件的命令或交互为起点，核对权限、事件取消和数据读写，在旧数据副本上验证升级与回滚。若需要第三方插件，请说明用途、是否必需及缺失时的影响，由我确认后再采用。

## 使用 Pumpkin 官方技能

这些技能用于开发和维护 Pumpkin 服务端。点击技能名可查看本仓库当前引用的官方 `SKILL.md`。

<!-- pumpkin-skills:start -->

| 官方技能 | 中文说明 |
| --- | --- |
| [`$pumpkin-contributing`](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc26eec3233cf2480e1c54fbecb8078135/.agents/skills/pumpkin-contributing/SKILL.md) | 在 Pumpkin 服务端仓库开始任何任务前先读。了解如何核对原版行为、复用现有接口，以及提交前要做哪些测试和自查。 |
| [`$pumpkin-block-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc26eec3233cf2480e1c54fbecb8078135/.agents/skills/pumpkin-block-parity/SKILL.md) | 核对方块能否放置、失去支撑后是否掉落，以及方块形状、相邻方块、红石信号和方块实体如何更新。 |
| [`$pumpkin-item-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc26eec3233cf2480e1c54fbecb8078135/.agents/skills/pumpkin-item-parity/SKILL.md) | 区分对空、对方块和对实体使用物品的流程，检查冷却、消耗、耐久、数据组件和发射器行为。 |
| [`$pumpkin-mob-parity`](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc26eec3233cf2480e1c54fbecb8078135/.agents/skills/pumpkin-mob-parity/SKILL.md) | 按原版行为分阶段实现生物。用跟踪清单记录差异，核对 AI 目标、寻路和每刻更新顺序，再逐项验证。 |

<!-- pumpkin-skills:end -->

### 获取与同步

本仓库通过 Git 子模块引用 [Pumpkin 官方技能](https://github.com/Pumpkin-MC/Pumpkin/tree/master/.agents/skills)。克隆时加上 `--recurse-submodules`，或在已有仓库根目录执行以下命令。

```sh
git submodule update --init -- .agents/skills/.pumpkin
```

初始化后，Agent 可通过 `.agents/skills/` 下的符号链接读取官方技能。如果系统不支持符号链接，可直接读取 `.agents/skills/.pumpkin/.agents/skills/` 下的技能。

Git 子模块固定到整个仓库的一次提交。要让本地子模块工作区只保留 `.agents/`，可执行 `git -C .agents/skills/.pumpkin sparse-checkout set --no-cone '/.agents/'`。

[Sync Pumpkin skills](.github/workflows/sync-pumpkin-skills.yml) 每天北京时间 04:17 检查官方 `master` 的 `.agents/skills/`，也可在 GitHub Actions 手动运行。工作流根据包含 `SKILL.md` 的目录更新符号链接和上表，有变化时一并推送到 `main`。遇到重名时保留本地技能，上表仍链接到官方原文。

中文说明在[列表生成脚本](.github/scripts/update-pumpkin-skills.py)中维护。新技能尚未补译时，表格会先显示官方原文。

## 玩家皮肤、头颅与 NPC 迁移

将本仓库的 `.agents/skills/` 一并提供给 Agent。支持技能的工具可用下列名称调用，其他工具直接读取链接中的文件。

- [`$pumpkin-skin-source`](.agents/skills/pumpkin-skin-source/SKILL.md) 识别在线玩家、正版账号、外置登录和固定纹理等来源。[Rust 纹理示例](.agents/skills/pumpkin-skin-source/assets/skin_source.rs)
- [`$pumpkin-player-head`](.agents/skills/pumpkin-player-head/SKILL.md) 将纹理用于头颅物品，迁移已放置的头颅。[Rust 头颅示例](.agents/skills/pumpkin-player-head/assets/player_head.rs)
- [`$pumpkin-npc-appearance`](.agents/skills/pumpkin-npc-appearance/SKILL.md) 区分全身玩家模型、宠物展示和装备，检查换肤与实体清理。

### 宠物插件示例

> 用 `$pumpkin-skin-source`、`$pumpkin-player-head` 和 `$pumpkin-npc-appearance` 迁移宠物插件。菜单里的头颅沿用旧配置，跟在玩家身边的宠物显示主人在服里的皮肤。断网时保留上次的外观。如果玩家已经收回宠物，即使这时才查到皮肤，宠物也不能重新出现。
>
> 先看看目标版本的 Wasm 接口能做哪些事，再写出用两个客户端测试的方法。主人换肤或收回宠物时，另一名玩家应该看到什么？

## 迁移后怎么测试

1. **启动插件。** Rust Wasm 插件用 `pumpkin-plugin-api` 提供的绑定。先在目标服加载最小插件，再逐个测试命令、权限、事件取消和出错时的处理。只有 Wasm 无法实现大部分功能时才考虑 Native。
2. **用旧数据再跑一次。** 新配置可用项目常用的格式，如 Rust 的 TOML。旧配置也要迁移。共用数据库时，用旧插件读回新插件改过的数据。一次性导入时，重复执行一次，检查有没有重复记录。试着恢复备份，确认切换后新增的数据能按约定处理。
3. **按 README 从头安装。** 写清支持的版本、依赖、安装位置和一条能看出插件是否正常工作的命令。详细用法、权限和配置放在插件的 `doc/` 里。全新安装和从旧版升级都要测试，用英语和简体中文客户端各看一次提示。记下和旧版不同的地方，没测过的功能写明怎么测。

## 文件驱动的插件翻译

Rust Wasm 插件可从数据目录的 `lang/` 读取译文。模板提供英语和简体中文 JSON，以及按玩家语言查找译文的 Rust 示例。[i18n 模板](templates/wasm-i18n/README.md)

## 构建与发布/商店更新

仓库提供面向 Rust `wasm32-wasip3` 和 Pumpkin Wasm API `0.2.1` 的 GitHub Actions 模板。接入后，拉取请求运行构建检查，每次分支推送以最后一个提交生成 Nightly 预发布版。正式版由维护者在默认分支手动运行 `Releases` 发布。需要上传 Pumpkin Market 时，由维护者在该流程中明确勾选，上传使用对应 GitHub 正式版的原始附件。复制方法、本地构建命令和商店配置见[模板使用说明](templates/wasm-plugin/README.md)。
