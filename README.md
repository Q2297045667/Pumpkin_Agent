# Pumpkin 插件迁移指南

Pumpkin_Agent 给服主、插件维护者和编程 Agent 提供一套通用的迁移规范，涵盖插件接口选择、旧数据兼容、客户端测试和发布。
准备迁移已有的 Minecraft 插件时，从 [AGENTS.md](./AGENTS.md) 开始阅读。
已有 Rust 插件要跟进 Pumpkin 时，先看[实际项目迁移示例](docs/plugin-migration.md)，再按需接入[构建模板](templates/wasm-plugin/README.md)。

本次以 [Pumpkin `7e06dabc2`](https://github.com/Pumpkin-MC/Pumpkin/tree/7e06dabc2) 为基线，目标为 Java 26.4.1（协议 779）和基岩版 1.26.70（协议 2259）。Rust SDK 为 `0.3.1+26.4.1-26.70`，插件接口为 `pumpkin:plugin@0.2.1`。示例按 Git 提交固定 SDK。若使用其他服务端构建，先核对其接口和锁文件。

## 如何使用？

将本仓库、原插件源码和目标 Pumpkin 源码放在 Agent 能读取的位置。
需要添加自己的迁移规范并跟进上游更新时，可以先 Fork 本仓库。
发起任务时，下面几项信息能帮助开发者判断要保留哪些行为，以及怎样检查。

| 提供什么 | 具体到什么程度 |
| --- | --- |
| 原版插件 | 原插件的源码路径或仓库、版本、运行平台，以及目标 Pumpkin 的版本或提交。 |
| 玩家操作 | 给出一条实际命令或一次完整操作，说明成功、无权限及操作取消时玩家会看到什么。 |
| 数据兼容 | 提供旧插件生成的配置、脱敏数据样本和数据库类型。说明切换后是否需要多台服务器同时读写。|
| 部署方式 | 原插件自带 Web UI 时，注明需要保留的页面操作和前置依赖及部署方法。 |
| 测试环境 | 提供本地 Pumpkin/Paper 最新版本测试服目录。需要 GUI、粒子或声音时，再提供客户端位置。 |

### 可直接使用的提示词

> 请按本仓库的 AGENTS.md，将〈原插件路径及版本〉迁移到〈目标 Pumpkin 版本〉。本地测试服位于〈Paper 目录〉和〈Pumpkin 目录〉，需要兼容〈数据库〉。请先检查服务端支持的插件接口、项目锁定的 SDK 和现有构建流程。
>
> 请以一条原插件的命令或交互为起点，核对权限、事件取消和数据读写，在旧数据副本上验证升级与回滚。若需要第三方插件，请说明用途、是否必需及缺失时的影响，由我确认后再采用。

## 玩家皮肤、头颅与 NPC 迁移

将本仓库的 `.agents/skills/` 一并提供给 Agent。支持技能的工具可用下列名称调用，其他工具直接读取链接中的文件。

- [`$pumpkin-skin-source`](.agents/skills/pumpkin-skin-source/SKILL.md) 识别在线玩家、正版账号、外置登录和固定纹理等来源。[Rust 纹理示例](.agents/skills/pumpkin-skin-source/assets/skin_source.rs)
- [`$pumpkin-player-head`](.agents/skills/pumpkin-player-head/SKILL.md) 将纹理用于头颅物品，迁移已放置的头颅。[Rust 头颅示例](.agents/skills/pumpkin-player-head/assets/player_head.rs)
- [`$pumpkin-npc-appearance`](.agents/skills/pumpkin-npc-appearance/SKILL.md) 区分全身玩家模型、宠物展示和装备，检查换肤与实体清理。

例如，可以这样交给 Agent 处理。

> 用 `$pumpkin-skin-source`、`$pumpkin-player-head` 和 `$pumpkin-npc-appearance` 迁移宠物插件。菜单保留旧配置里的固定头颅，跟随宠物显示主人当前的服内皮肤。断网时保留上次外观，收回宠物后不能因查询晚到而重新出现。请核对目标 Wasm 接口，并给出双客户端验收步骤。

## 如何检查

- **功能与接口。** Rust Wasm 插件用 `pumpkin-plugin-api` 提供的绑定，先在目标服务端加载最小插件，再逐项迁移命令、权限、取消和失败路径。只有 Wasm 无法实现大部分功能时才考虑 Native。

- **配置与存档。** 新配置使用语言自带支持（如 Rust 可使用 TOML），旧配置文件也要迁移。沿用原库时，用旧插件读回新插件修改过的数据。一次性导入时验证重试不会重复创建记录，并演练如何恢复备份、处理切换后新增的数据。

- **安装与使用。** 迁移后，插件 README 应给出支持版本、依赖、安装位置和一个能验证安装成功的操作。详细命令、权限和配置写在插件项目的 `doc/`。分别在全新安装和旧数据迁移后验证主要操作，用英语和简体中文客户端核对提示。记录实测结果和已知差异，未验证的功能附上可复现的步骤。

## 文件驱动的插件翻译

Rust Wasm 插件可从数据目录的 `lang/` 读取译文。模板提供英语和简体中文 JSON，以及按玩家语言查找译文的 Rust 示例。[i18n 模板](templates/wasm-i18n/README.md)

## 构建与发布/商店更新

仓库提供面向 Rust `wasm32-wasip3` 和 Pumpkin Wasm API `0.2.1` 的 GitHub Actions 模板。接入后，拉取请求运行构建检查，每次分支推送以最后一个提交生成 Nightly 预发布版。正式版由维护者在默认分支手动运行 `Releases` 发布。需要上传 Pumpkin Market 时，由维护者在该流程中明确勾选，上传使用对应 GitHub 正式版的原始附件。复制方法、本地构建命令和商店配置见[模板使用说明](templates/wasm-plugin/README.md)。
