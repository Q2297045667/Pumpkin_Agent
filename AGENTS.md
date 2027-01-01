# Pumpkin 插件迁移指南

> 本指南是为哪些想要迁移到 Pumpkin 但是苦于没有对应的插件和哪些没有开发能力的服务器管理员提供的临时解决方案，利用 AI Agent 快速迁移到 Pumpkin 的 WIT 接口。

## 准备工作

- 阅读本指南的全部 `README.md` 说明，这个说明既是给人类阅读的也是给 Agent，可以当作是 `AGENTS.md`。

- 先确认使用者要部署的服务端。未指定版本而要求跟进最新 Pumpkin 时，使用[官方最新正式版](https://github.com/Pumpkin-MC/Pumpkin/releases/latest)的标签。本指南对应 `0.3.1+26.4.1-26.70`，WIT 为 `pumpkin:plugin@0.2.1`。

- 如果需要迁移 API 版本按[实际插件升级步骤](docs/plugin-migration.md)检查、Minecraft 协议、WIT、SDK 来源和锁文件。

- 插件加载接口选择，优先使用 Rust `wasm32-wasip3`，接入 Wasm，仅在 Wasm 无法覆盖大部分功能时才考虑 Native，如果只有部分接口不适用或无法满足插件要求时应向使用者说明。
  - **Wasm** 从 [SDK](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-api)、[WIT](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-wit) 获取接口信息，列出与原插件使用的 API 对应列表。
  - **Native** Native WIT 可复用 SDK 和 WIT 接口，编译为目标平台动态库。当需要 Rust ABI 直接对接核心时才需要核对 [`PLUGIN_API_VERSION`](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-core/src/plugin/mod.rs)。

- 查阅与所选接口、语言和原插件平台相关的文档。文档示例与目标版本有出入时，以对应的接口定义、Pumpkin 实现和实际的结果为准。
  - [Pumpkin Plugin Knowledge Base](https://book.vypal.me/)：查阅 Wasm 插件接口、版本差异和使用示例。
  - [Pumpkin 官方插件开发文档](https://docs.pumpkinmc.org/plugin-dev/introduction)：查阅各语言的开发入口、项目结构和构建方式。
  - [从 Bukkit 迁移至 Pumpkin](https://docs.pumpkinmc.org/plugin-dev/migrating-from-bukkit/)：查阅命令、事件、GUI、配置与数据存储的迁移示例。
  - 其他语言的官方插件示例：[C](https://github.com/Pumpkin-MC/pumpkin-api-c)、[C#](https://github.com/Pumpkin-MC/pumpkin-api-cs)、[D](https://github.com/Pumpkin-MC/pumpkin-api-d)、[GO](https://github.com/Pumpkin-MC/pumpkin-api-go)、[Kotlin](https://github.com/Pumpkin-MC/pumpkin-api-kt)、[Python](https://github.com/Pumpkin-MC/pumpkin-api-py)、[Rust](https://github.com/Pumpkin-MC/pumpkin-plugin-examples)、[TypeScript](https://github.com/Pumpkin-MC/pumpkin-api-ts)、[Zig](https://github.com/Pumpkin-MC/pumpkin-api-zig)、[WIT](https://github.com/Pumpkin-MC/pumpkin-plugin-wit)

- 分析原插件的项目类型和详细功能。
  先确认它运行在 [Pumpkin](https://github.com/Pumpkin-MC/Pumpkin) 服务端、[Vine](https://github.com/Pumpkin-MC/Vine) 代理端还是同时两端，再从入口、命令、事件监听器和数据读写代码追踪实际行为。

  列出核心功能、权限节点、前置依赖、配置项、数据文件和数据库类型。关键行为含糊时，在原平台运行一次，记录操作步骤与结果，供迁移后对照。

## 规划迁移

为每项功能写出原有行为、需要使用的 Pumpkin 接口、所需依赖和测试方法。
先迁移一个核心功能，从命令或事件入口开始直到玩家使用。涉及数据库时需要核对数据库兼容性。

**插件依赖**：最终确定使用哪些第三方插件前，须询问 Agent 使用者，并说明每项依赖解决什么问题、是否必需，以及缺失时会影响哪些功能。找不到合适替代品时，简单且独立的功能可在许可允许的范围内嵌入插件；复杂功能应先查阅文档，再与使用者确定方案。

| 原需求 | 可选插件 |
| --- | --- |
| 基础命令 | 核对命令名、参数和权限。[VEssentials](https://market.pumpkinmc.org/plugin/IFGGQmCS) |
| 共享余额 | 核对账户标识及扣款、退款接口。[PVault](https://github.com/vyPal/PVault) |
| 权限与权限组 | 核对权限节点、默认值和组继承。[GourdPerms](https://market.pumpkinmc.org/plugin/9WfbQ2h0) |
| 随机安全传送 | 核对目标世界、安全位置条件和失败结果。[GourdRTP](https://market.pumpkinmc.org/plugin/56jjI1s0) |
| 占位符 | 核对注册与解析接口和可用的玩家上下文。[PumpkinPIE](https://github.com/Rennex07/PumpkinPIE) |
| 世界编辑 | 按需核对选区接口和结构文件格式。[WorldEdit for Pumpkin](https://github.com/PumboMC/WorldEditPumpkin) |
| 持久化文字全息图 | 核对创建、更新和重启后的恢复方式。[SimpleHolograms](https://github.com/Rennex07/SimpleHolograms) |

更多候选插件可到 [Pumpkin Market](https://market.pumpkinmc.org/) 搜索。

## 项目文件结构

先列出各条命令和事件用到的功能，找出可以共用的校验、数据读写和消息处理逻辑。按功能命名文件和目录。
小型 Rust 插件可直接使用根目录的 `src/`。多模块插件可参考 [PVault](https://github.com/vyPal/PVault) 的 Cargo 工作区，按需采用以下布局。

```text
├── Cargo.toml                    工作区成员和共享依赖
├── Cargo.lock                    工作区锁文件
├── crates/
│   ├── <插件名>/
│   │   ├── Cargo.toml
│   │   ├── src/
│   │   │   ├── lib.rs            插件入口、生命周期和注册
│   │   │   ├── commands/         命令注册、补全和各子命令
│   │   │   ├── events/           按事件类型拆分的监听器
│   │   │   ├── config/           配置解析、校验和旧配置迁移
│   │   │   ├── runtime/          共享状态、任务调度和重载
│   │   │   ├── storage/          数据读写和数据库适配
│   │   │   ├── integrations/     第三方插件接入
│   │   │   └── <功能名>/          每项独立功能的实现
│   │   └── tests/                 该包的集成测试
│   └── <插件名>-core/              可独立测试的共享业务逻辑
├── assets/                         默认配置、图标和资源模板
│   └── lang/                      en_us.json 和 zh_cn.json 等语言文件
├── docs/                           使用、配置与迁移说明
├── tools/                          资源生成、转换和检查工具
└── README.md                       安装步骤和文档入口
```

需要跨包复用或独立构建、测试时，再把核心逻辑、存储、语言库或 IPC 客户端拆成独立的 crate。单元测试跟随对应模块，集成测试放在所属包的 `tests/` 下。

默认资源只维护一份，服主修改的文件保留在插件数据目录。使用[语言模板](templates/plugin-i18n/README.md)时可沿用 `i18n/lang/`。
若改用 `assets/lang/`，将 `fallbacks.toml` 与译文一起移动，同时更新 [build.rs](templates/plugin-i18n/build.rs) 的扫描和变更监听路径、[src/load.rs](templates/plugin-i18n/src/load.rs) 的 `include_str!` 路径及[基准测试](templates/plugin-i18n/benches/lookup.rs)的样例目录。

| 拆分对象 | 文件与职责 |
| --- | --- |
| 命令 | 每个独立命令或子命令一个文件，如 `commands/lookup.rs` 和 `commands/rollback.rs`。集中注册和分发，复用权限检查、参数解析、补全和回复逻辑。别名指向同一处理函数。 |
| 功能与事件 | 每项功能单独成文件，复杂功能再按职责拆成子目录。命令和监听器调用同一份业务实现。例如，PumpTrace 的 `commands/apply.rs` 校验确认码和权限，`rollback/apply.rs` 执行回滚计划。 |
| 数据库 | 每种已支持的后端独立成文件或子目录，如 `sqlite.rs`、`mysql.rs` 和 `postgres.rs`。共用数据模型和读写流程，把连接方式、参数绑定和 SQL 方言的差异留在对应后端。 |

**合并多个插件时，按功能划分源码、配置项和资源目录。** 保留原命令风格和别名，统一业务实现、运行状态、主配置和语言文件。旧目录和旧配置键由迁移代码读取，避免按来源插件维护多套实现。
例如，PumpExplore 的 `/pe reload`、`/bs reload` 和 `/dcaves reload` 都调用 `commands/reload.rs` 中的同一个处理函数，重载同一份 `config.yml`。

## 按需使用世界生成与结构技能

先判断原插件在哪个时机修改世界。按实际的代码和调用环节读取对应技能，跨环节可共用已校验的模板、坐标和资源版本。

| 原插件行为 | 使用的技能 | 核验重点 |
| --- | --- | --- |
| 替换地形、创建独立世界或在新区块追加建筑 | [`pumpkin-worldgen`](.agents/skills/pumpkin-worldgen/SKILL.md) | 核对基础生成器与叠加层、种子和世界过滤。改变探索顺序检查接缝，重载后检查是否重复注册。 |
| 放置原版模板、跨区块建筑或在已有世界分批写入 | [`pumpkin-structure-placement`](.agents/skills/pumpkin-structure-placement/SKILL.md) | 明确最小角与中心点，检查旋转、已有容器冲突、卸载中断和重启后的实际方块。 |
| 提取或迁移 PumpExplore、BetterStructures 的建筑和模块包 | [`pumpkin-structure-import`](.agents/skills/pumpkin-structure-import/SKILL.md) | 从资源副本追踪模板、生成器、战利品和生物池，分别验证手动放置、自然生成和模块拼接。 |

已有世界的补建会改写存档。用测试副本验证覆盖范围和恢复方法，不能用区块加载或发送事件代替首次生成。

## 按需使用玩家外观技能

迁移 NPC、宠物、头颅菜单或换肤功能时，先判断原插件需要的是固定纹理、随账号更新的皮肤，还是服内实际显示的外观。按下面的入口读取对应 `SKILL.md`。
Agent 不支持技能发现时，直接按相对路径读取即可。

| 需要什么 | 使用的技能 | 测试方式 |
| --- | --- | --- |
| 从会话、账号、外置登录、旧配置或皮肤库获取纹理 | [`pumpkin-skin-source`](.agents/skills/pumpkin-skin-source/SKILL.md) | 记录账号、来源、纹理原值和签名。换肤后检查缓存是否刷新，断网后看显示哪张皮肤。 |
| 将玩家资料或自定义纹理用于菜单、装备和方块 | [`pumpkin-player-head`](.agents/skills/pumpkin-player-head/SKILL.md) | 放置、重启和破坏后，对比物品的 `minecraft:profile` 和方块实体的 `profile`。 |
| 让 NPC 使用玩家模型，或让宠物显示玩家头颅 | [`pumpkin-npc-appearance`](.agents/skills/pumpkin-npc-appearance/SKILL.md) | 按模型选择接口，分清主人、实体和皮肤来源。让另一名玩家观察换肤和收回宠物的过程。 |

涉及原始包时另查宿主版本和客户端协议，Java 26.4 与 26.4.1 在 WIT 中都可能显示为 `V264`。
插件内共用同一套来源解析，按需传递纹理值和签名。跨插件共享时沿用双方约定的版本化接口，不传递宿主资源句柄。

## 开始迁移

如果改动会影响核心功能、旧数据或部署方式，先向使用者说明原因和可选方案，确认后再改。

- **Rust Wasm 绑定**：以实际的 `Cargo.toml`、`Cargo.lock` 和插件入口为起点。使用与目标正式版标签匹配的 SDK，尽量避免手写或者在项目目录拉一坨大的。
手写绑定项目用 `pumpkin-plugin-api` 实现 `Plugin`，通过 `pumpkin_plugin_api::register_plugin!` 导出。
命令、事件、调度和 IPC 迁完后清理重复的 Pumpkin `wit/`、`wit_bindgen::generate!`、手写导出及其专用依赖。保留其他 WIT 接口、配置、翻译和资源生成步骤。

- **生命周期**：`new()` 和 `metadata()` 同步执行，`metadata()` 只返回元数据，不调用宿主接口或读写文件。
在 `on_load` 中读取数据、注册权限和监听器，等待 `ctx.register_command(...).await` 完成。`on_unload` 要能清理只初始化了一部分的资源和定时任务。
为每个函数编写文档，写明用途，并按需说明参数、返回值、副作用和失败结果。复杂分支可就近注释，例如说明事件取消后为何要退款。

- **依赖版本**：先检查依赖是否稳定、是否兼容目标环境，再选较新的版本，最后比较性能。比如 Rust 项目需要解析 JSON 时，可以考虑 `sonic-rs` 等高性能的依赖。

- **测试与工具**：单元测试优先使用插件的实现语言。Rust 插件可用 `#[test]` 覆盖余额计算、冷却判定和旧记录解析，将适用的检查接入项目。用 `rustfmt` 检查格式、Clippy 检查代码、`typos-cli` 检查拼写、`cargo-machete` 排查闲置依赖。
调查内存分配时，可在支持的本地目标上选用 `cargo-heaptrack`。

- **性能与游戏 tick**：将慢查询和大文件读写安排在宿主支持的异步接口或后台任务中，避免拖慢游戏 tick。能否使用多线程取决于目标运行时。并行处理时仍须保持事件与存储操作的顺序，尤其要避免两次并发操作重复扣款。优化前后用同一份数据比较耗时和内存占用。

- **虚拟数据包**：如果不需要修改实际内容（如菜单、NPC、Anti-Xray）等不需要和原有的存档或者物品交互的插件时尽量使用虚拟数据包发包的方式实现，以避免出现将菜单内的物品拿出 GUI 刷物品的 bug，并注意网络流量和性能损耗。

- **插件间 API**：功能有明确的联动需求时，可通过目标宿主支持的接口供其他插件调用，记录接口版本、参数、返回值和失败条件。
例如 [PVault 消费端](https://github.com/vyPal/PVault/tree/master/examples/ipc-consumer) 同时依赖 Cargo 客户端库和运行中的服务提供方。必需插件用其元数据名称写入 `PluginMetadata.dependencies`。可选联动另测提供方缺失、停用、版本不兼容和返回错误等。

- **命令、事件与网络**：优先使用 Pumpkin 的命令、传送、物品和 GUI 等高层 API，需收发数据包时使用 Pumpkin 自带的网络接口。保留命令名、别名、参数补全、权限检查及控制台支持。

- **配置与数据**：新插件使用所属语言的常用配置（如 Rust 可使用 TOML），为有变化的配置项列出旧键、新键、单位和填写示例。按内容区分设置与玩家数据。例如，传送冷却时长属于设置，旧 `config.yml` 内的传送点、领地和余额属于待迁移数据。为新插件的玩家数据选择新存储时优先使用 SQLite，沿用旧库时遵循原插件的后端和结构。

- **玩家语言**：使用独立的文件语言表，提供 `en_us` 和 `zh_cn`。Rust 插件可接入[通用语言模板](templates/plugin-i18n/README.md)，沿用插件自己的 Pumpkin SDK 和文本组件。迁移时保留旧语言文件、消息键、占位符与回退规则。
命令回复、广播和延迟通知在发送时读取每个接收者的客户端语言，控制台使用配置语言。安装和重载时读取文件，热重载先校验整套译文。验证同语种局部覆盖、语言切换、参数顺序、删除译文和错误回滚。需要将翻译公开给其他插件时查看[宿主翻译接口](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-wit/v0.2/i18n.wit)。

- **Web UI**：原插件附带前端时，优先询问使用者复用原前端还是全新制作，让迁移后的后端继续支持页面使用的请求路径、数据字段和身份验证方式。将前端和插件本体分开打包发布，并标明配套版本。
例如，管理页面允许编辑传送点时，用原页面打开一个旧传送点，保存新坐标，刷新后再到游戏中传送并核对落点。

- **API 缺口**：若缺口影响核心功能、数据兼容或部署方式，列出受影响的操作及可选方案，与使用者确认后再调整范围。可以延期的非核心功能应保留关联数据，并记录缺少的接口和当前可用的替代操作。

## 数据兼容

在遇到一些使用数据库等插件时需要先询问使用者是否需要兼容原有的数据库数据，并为每种承诺支持的格式准备旧插件生成的样本或脱敏副本。

记录旧插件版本、数据位置、后端数据库（如 SQLite、MySQL、PostgreSQL）、文件格式（如 YAML、JSON、NBT）、表前缀、结构版本和关键字段。
逐项检查玩家 UUID、世界标识、坐标与朝向、金额精度、时间单位及记录间的引用。遇到未知版本、世界或身份，保留原始值，并在报告中标出来源表名或文件名、记录标识和失败原因，供服主定位。

先问清切换后哪些服务端还要读写数据库。新旧插件共用原库时，保留旧字段的含义和约束。比如给表加了必填列，就用旧插件原来的插入语句写一条记录，看看新旧插件能否正常读写。

| 数据迁移 | 测试方式 |
| --- | --- |
| 兼容原有数据库 | 在同一份数据库副本上，用旧插件写一条记录，再用新插件读取、修改。重启后，用两个插件分别读取，检查是否都能看到新值。允许多服同时写入时，再让两台服务器同时修改同一条记录，检查最后保存的值。 |
| 一次性导入/导出 | 在临时目标中导入，核对记录数、关键引用及适用的汇总值（如余额总额）。模拟中断并重试，再完整运行一次，核对是否重复建档、增加余额或发放物品。 |

### 测试、切换与回滚

1. 在独立环境测试，从备份恢复一份可供旧插件读取的副本。记录备份对应的时间和数据版本。若存档含方块状态数字 ID，跨 Minecraft 版本时一起备份世界和插件数据，在副本中核对方块、容器及其内容。
2. 正式操作前让相关服务停写，或取得一致性快照并明确如何补入快照后的写入。用事务或临时目标执行写入，记录成功、冲突、失败的数量和原因。
3. 用原玩家的账号找到旧传送点“矿场”，传送后检查世界、坐标和朝向。修改“矿场”的位置并重启服务端，再传送一次。新旧插件共用数据库时，用旧插件也试一次，落点应该是新位置。
4. 在回滚说明中分别写清如何恢复旧服务、如何处理切换后的新增或修改记录。例如，若约定保留切换后新建的传送点，应在副本上测试如何带回这些记录，再用旧端按名称查找、传送并核对落点。

## 测试

优先用现有测试服。比如从 Paper 迁移时，先确认本地 Paper 和 Pumpkin 的目录、Pumpkin 版本和启用的 API。其他平台也用原来的运行环境做对照。需要进游戏时再确认客户端位置。已经提供过的路径和版本直接用，缺少测试服时再搭建。

### 安装和升级

1. 在干净的环境中构建插件，把插件和依赖放进独立的测试目录。测试正式版时，直接下载该版本的发布附件，核对 SHA-256。
2. 分别测试全新安装和从旧版升级。启动时看日志里的插件名、版本和权限是否正确，运行、卸载和停服时留意报错。
3. 写入一条数据，重启服务端并加载同一个世界，检查刚才的改动是否保留。支持多个平台时，每个平台都要记下用的是哪个文件。

### 进服测试

- 先按正常流程操作一次，再试参数错误、权限不足、缺少依赖和执行失败。比如用没有权限的账号传送到“矿场”，玩家应该收到拒绝提示，位置和余额都不变。重启后再查一次保存的数据。
- 两个插件监听同一事件时，先单独测试，再一起加载。交换加载顺序后，从启动日志确认谁先加载。用协议客户端分别试主手和副手、取消交互以及不同的乘坐状态。检查一次操作是否触发了两次，玩家位置、物品和偏好设置是否符合预期。
- 如果支持热重载，重载后只执行一次命令或触发一次事件。检查有没有重复监听、重复扣款或丢失数据。
- 用英语和简体中文客户端触发同一条提示，看看玩家名、金额等参数是否显示正确。用真实客户端操作菜单，查看全息图和粒子，听一下音效。插件支持 Java 版和基岩版时，两边都要测。

测试记录写清在哪个版本、用什么数据、做了什么、预期和实际结果各是什么。比如“无权限玩家尝试传送到矿场，收到拒绝提示，位置和余额都没变”。没测过的版本、平台或功能标为“未测试”，附上测试步骤。

## 编写文档

用服主和玩家平时熟悉的说法。写命令时给一个能直接用的例子，说明谁有权限执行、执行后会发生什么。

| 位置 | 读者应能据此完成的操作 |
| --- | --- |
| `README.md` | 插件图标，了解用途、Wasm 或 Native 产物和依赖版本。按说明将插件放入目标位置、首次启动，并用一个命令或操作核对预期结果。 |
| 文档说明 | 查询命令、别名、参数、权限节点及默认权限，照示例执行。知道各配置项的用途、默认值、生效条件，以及是否需要重启。 |
| `docs/MIGRATION.md` | 确认支持的旧版本、数据库及文件格式，区分手动重填的配置和自动导入的数据，依次完成备份、演练、切换、核验和恢复，并能找到冲突记录。 |
| 功能对照 | 写清哪些功能已实现，哪些和原版有差异，哪些延期或还没测试。说明影响和替代方法。工具链、SDK、构建特性、测试环境和结果。未完成事项可列在 `docs/TODO.md`，写明原因。 |

小型插件可将上述说明合并到一份 README，以服主能找到安装、迁移和恢复步骤为准。

不要将测试数据和更新内容等“垃圾”的多于数据写入文档，请保持文档的专业性和简约易懂的内容。

## 构建流程

推送插件项目到 GitHub 前，至少准备 `Releases` 和 `Nightly` 两个可执行的构建入口。两者可以共享编译与打包脚本。分别验证两条流程生成的文件和插件版本号，并在目标 Pumpkin 上加载插件。
每次构建都要附上对应的提交更新记录，让服主能查到这一版改了什么。Rust Wasm 项目用锁定的 SDK 构建，CI 在本机目标运行单元测试，检查 Wasm 组件、`pumpkin:plugin/metadata` 导出版本、WASI 导入和附件校验和。
无需另行检出 Pumpkin 源码比对 WIT 或手工维护回调清单。接口兼容性在目标宿主上实测。[构建与发布模板](templates/wasm-plugin/README.md)

| 入口 | 触发与产物 |
| --- | --- |
| `Nightly` | 推送提交后自动运行。仓库模板对任一分支的每次推送构建一次，以该次推送的最后一个提交发布 GitHub 预发布版。 |
| `Releases` | 由使用者手动发布，启用常规发布优化，输入正式版本号，如 `1.2.3`，将构建结果发布到 `v1.2.3`。 |
| Pumpkin Market | 经使用者确认后，在 Studio 查找或创建条目，预览中英文介绍、命令和权限。将数字 ID 存入 Actions 变量 `PUMPKIN_MARKET_PLUGIN_ID`，令牌存入密钥 `PUMPKIN_MARKET_TOKEN`。在 `Releases` 勾选商店上传，使用 GitHub 正式版原附件，核对版本、校验和与审核状态。[商店配置与排障](templates/wasm-plugin/README.md#可选的-pumpkin-market-发布) |
