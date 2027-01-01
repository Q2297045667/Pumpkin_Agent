---
name: pumpkin-structure-import
description: 向 Pumpkin 导入建筑模板、Sponge v2/v3 .schem、TOML、战利品和 WFC 模块地牢，支持清点与迁移 PumpExplore 和 BetterStructures 建筑包。用于分析资源关联、复用生成与放置流程、排查建筑能手放却不自然生成的问题。
---

# 导入 Pumpkin 结构资源

先区分任务要的是原始资源、迁移后的可用内容，还是插件的实现方法。取文件时保留原路径和字节。迁移时还要核对资源间的引用和实际加载结果。复用算法时直接从下方源码入口追踪，目标插件不必依赖 PumpExplore。

以下按 PumpExplore `0.1.0` 的本地源码说明，路径相对其项目根目录。该版本在 `crates/pumpexplore/Cargo.toml` 锁定 Pumpkin `7e06dabc`，与[指南的正式版](../../../docs/plugin-migration.md)都用 WIT `0.2.1`。下文的内容规则与容量限制属于 PumpExplore。

## 清点与提取

- **源码**取 `assets/` 的示例模板和战利品表。`vault_1` 至 `vault_6` 是 `crates/pumpexplore/src/templates/vault/` 生成的整座地牢。原版延迟战利品预设也有代码定义。文件清单不会列出这些内容。
- **运行数据**先用 `/pe setup` 确认目录。Wasm 显示的 `data/content` 对应宿主机的 `plugins/data/PumpExplore/content/`，`data/structures` 对应同级的 `structures/`。只有 `content/` 不存在且旧 `structures/` 含已识别资源时才使用后者，两棵目录不合并。根配置、语言、世界和玩家数据另行备份。首次启动时已有 `config.yml` 会跳过旧配置合并。
- **外部包**使用用户提供的本地副本。检查来源、授权、配置与命令方块。只拿到 Wasm 时，不能从默认资源推断服主改动、旧包或完整源代码。

在 Pumpkin_Agent 根目录运行 [extract_content.py](scripts/extract_content.py)，需 Python 3.9 以上。以下假定两个项目同级。`root` 可换成测试服资源快照的实际路径。

```sh
root=../PumpExplore/assets
tool=.agents/skills/pumpkin-structure-import/scripts/extract_content.py
python3 "$tool" "$root"
```

需要导出时，在源目录外创建新副本，并比较两个清单。

```sh
work=$(mktemp -d) &&
python3 "$tool" "$root" --output "$work/content" > "$work/source.json" &&
python3 "$tool" "$work/content" > "$work/copy.json" &&
cmp "$work/source.json" "$work/copy.json"
```

脚本只清点下表中的文件，输出相对路径、字节数与 SHA-256。保留停用包、同名文件和未引用资源，拒绝资源树内的符号链接和已存在的输出目录。只对静态副本运行。出错时不要安装部分输出。清单一致只说明文件复制一致，`.schem` 仍需解码。

## 从文件还原依赖

| 入口 | 继续追踪 |
| --- | --- |
| `templates/*.toml` | 只读这一层。`palette`、`layers`、`rules`、`mobs` 和内联 `chest/barrel`。`generation.examples` 关闭后会跳过四份内置示例的同名 TOML，即使改过文件。 |
| `schematics/*.schem` | 同目录同名 `.yml` → `generatorConfigFilename` → `generators/*.yml` 或内置预设。核对各自的箱子表与木桶表。基座由建筑的 `pedestalMaterial` 指定。 |
| `modules/*.schem` 与同名 `.yml` | `module_generators/*.yml` 的 `startModule` → 起点、`cloneConfig`、六面连接、旋转和层号。`[pool:名称]` 指向 `spawn_pools/*.yml`，`[exit]` 指向 `components/*.schem`。 |
| `treasures/*.yml` 与根 `lootify.json` | 区分内置表、同名覆盖、分组权重和命令追加的物品。保留原容器的物品、附魔与数量。 |
| `content_packages/*.yml` | 按 `contentPackageType` 和 `folderNameV2` 在 `schematics` 或 `modules` 中排除停用子树，再检查生效文件重名。 |

除 TOML 和根文件外，分目录递归收集。按类别和区分大小写的文件主名建索引，引用不能直接拼成磁盘路径。普通建筑、TOML 和整座内置地牢还共用模板名。按[格式、标记和地牢规则](references/formats.md)逐项核对。可用其中的单格样本隔离自然生成问题。交付时列出每个入口的来源、依赖、可用方式、跳过原因和未转换字段。

## 追踪实现

在 PumpExplore 的 `crates/` 下按需查看这些路径。重点是让同一份模板同时服务于主组件和 worker。

1. `pumpexplore/src/storage/content.rs` 选择资源根。`import/`、`templates/` 解码后由 `catalog/mod.rs::Catalog::open` 汇总。`catalog/registry/` 与 `catalog/compiler.rs` 将调色板编译为当前宿主的状态 ID、基座、容器和生物标记。`tools/registry/` 位于项目根，从锁定的 SDK 检出目录生成构建期查询表。
2. **手动放置**从 `pumpexplore/src/commands/place.rs` 到 `placement/prepare.rs`、`placement/mod.rs` 和 `placement/blocks.rs`。按[结构放置技能](../pumpkin-structure-placement/SKILL.md)预检、分批、读回。手动放置普通模板的随机源还混入世界时间，不能据此判断自然生成是否可复现。
3. **自然生成**从 `pumpexplore/src/catalog/region.rs` 筛选每个世界的内容，`runtime/overlays.rs` 注册 Features 层。`pumpexplore-worker/src/worldgen.rs` 先为地牢预留高度，再按类别网格、距离、地形、高度、群系与权重选择普通建筑。`batch.rs` 写入方块和稀疏结构 NBT。按[世界生成技能](../pumpkin-worldgen/SKILL.md)检查阶段、重载和区块归属。
4. **预生成和探险事件**另查 `pumpexplore/src/pregen/` 的半径、TPS 暂停与取消，`runtime/scheduler.rs` 的世界、玩家和实体周期，以及 `environment/`、`mobs/structure.rs`。缺氧、塌方、老化和守卫技能需要运行期处理。按需移植 `config.yml`、语言和别名，复制建筑文件不会带走这些行为。

## 验证与排查

在一次性测试世界执行管理员命令，控制台去掉 `/`。先用 `/pe debug` 确认空闲，执行 `/pe reload`，检查日志和跳过清单。用 `/pe list` 查模板，`/pe modules` 查外部模块生成器。`/pe debug` 只显示叠加层总数，无法确定具体接入了哪个世界。

- 全新默认资源下执行 `/pe place crypt shallow minecraft:overworld 8 130 8`。等 `/pe debug` 回到 `IDLE`，检查最小角 `(5,130,5)`、朝南箱子 `(8,131,6)` 和守卫标记 `(8,131,9)`。原地再试应报告已有箱子冲突。重启后复查槽位和守卫，`/pe recent` 只保留本次运行的手动记录。
- 例如 `schematics/tower.schem` 仅能手放时，检查同目录的 `tower.yml`。若要采用内置地表规则，可在副本中设置 `generatorConfigFilename: generator_surface_global.yml`。再查启用状态、权重、层类型、地形、群系、网格和以原点为中心的保护范围。普通建筑宽或深超过 48 格会被自然生成筛掉。
- 核对 `generation.enabled`、`worlds`、`dimensions` 和 `valid-worlds`。`new-worlds` 是未列出世界的默认值，也会影响已有世界。测试时只放行目标世界，打开 `generation.debug`，在符合条件的**新区块**核实坐标与存档。预生成不会重做旧区块。要保留旧地形，还需分别核对 `environment.collapse` 和 `environment.aging` 的世界范围。
- `0 WFC` 仍可能有内置地牢。反过来，若某世界有符合维度、高度等条件的非独立 WFC 生成器，`catalog/region.rs` 会把该世界的 `dungeon` 层留给它，`vault_1` 等整座地牢仍可手动放置。
- 外部包用 `/pe modules` 列出的完整文件名替换示例中的 `fort.yml`。普通生成器可用 `/pe generateModules fort.yml minecraft:overworld 8 192 8` 在空地试放。`isWorldGeneration: true` 时只传 `/pe generateModules fort.yml`，它会创建独立世界并返回 `/pe tp` 命令。检查房间连通、出口、箱子和跨区块接缝。
- 在副本中把 `generation.dungeon-rooms` 临时改为超出允许范围的 `10`，确认重载失败后先前可用的生成器仍工作。恢复配置再重载。
