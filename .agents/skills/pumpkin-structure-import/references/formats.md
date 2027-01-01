# PumpExplore 的模板、标记与模块

用 PumpExplore 本地的 `docs/STRUCTURES.md`、`docs/MODULES.md` 和同一版本的实现核对。下文的主组件路径相对 `crates/pumpexplore/src/`，共享算法相对 `crates/pumpexplore-engine/src/`。仅提取文件时无需解码。需要编写转换器或诊断加载结果时，按输入类型继续。

## TOML 与普通剪贴板

- `templates/mod.rs::parse` 按 Y 从底到顶读 `layers`，每层按 Z 逐行、行内按 X 逐字符。检查层深、行宽、符号和 `palette`。空格保留地形，显式 `air` 挖空。`rules.weight = 0` 或 `kinds = []` 可用于只手放的样本。
- `import/schematics/` 先读同目录同名的 `.yml`。未指定 `generatorConfigFilename` 时只手放。自定义生成器缺失会令加载失败，已知预设可以没有文件。生成器 `isEnabled: false` 会连手放一起停用。没有有效 `structureType` 时不会进入自然生成候选。
- 普通建筑以 X/Z 水平中心为锚点，最小角分别减去宽、深的一半向下取整。自动选高加 `y_offset` 或剪贴板的垂直偏移，手动显式 Y 直接作为底层。模块按最小角定位，忽略剪贴板偏移。出口组件单独应用自身的三轴偏移。
- `catalog/compiler.rs` 将 `structure_void` 和 `barrier` 当作保留原地形的标记。`bedrock` 只用于可选基座。读取宿主注册表解析完整方块状态，保留原始名称和属性用于迁移。检查[状态回读示例](../../pumpkin-structure-placement/assets/palette.rs)。

### 用单格样本检查自然生成

在一次性普通主世界使用空资源目录，将下例保存为 `templates/aerial.toml`。这能把生成阶段和世界筛选的问题与大型模板的地形限制分开。

```toml
palette = { L = "lime_concrete" }
layers = [["L"]]

[rules]
kinds = ["sky"]
```

1. 在测试副本的 `config.yml` 中关闭 `generation.examples` 和 `generation.enabled`。生成并保存一个对照区块，例如控制台执行 `forceload add -504 520`，待加载后解除本次强加载并正常停服。
2. 重启后打开 `generation.enabled` 和 `generation.debug`。仅将 `generation.grid.sky` 改为 `{distance: 1, offset: 0}`，保留其他网格。执行 `pe reload`。这种密度只用于测试。
3. 用 `forceload add 520 520` 首次生成远处的区块。按日志 `PumpExplore Sky aerial at 520 <Y> 520` 中的实际高度执行 `execute if block 520 <Y> 520 minecraft:lime_concrete`。若这里已生成或没有合适空间，换一处未生成且在保护区外的区块中心。
4. 卸除新增的强加载并保存。核对新区块中心有标记，先前保存的对照区块没有补建。自然生成不会在 `pe recent` 留下手动记录。

## Sponge 解码

以 `import/sponge/{mod,nbt,blocks,entities}.rs` 为准。先识别原始或 gzip Java NBT，接受根本身或 `Schematic` 包装，按 `Version` 分支。

| 字段 | v2 | v3 |
| --- | --- | --- |
| 调色板和索引 | `Palette`、`BlockData` | `Blocks.Palette`、`Blocks.Data` |
| 方块实体 | 根 `BlockEntities`，兼容 `TileEntities`，数据在条目本身 | `Blocks.BlockEntities`，具体载荷在条目 `Data` |
| 偏移 | 优先 `Metadata.WEOffsetX/Y/Z`，否则取 `Offset` | `Offset` |

1. 解压、分配和遍历前限制尺寸。该版本单文件输入和展开后各至多 2 MiB，同一解码预算累计展开 16 MiB，NBT 最深 32 层、最多 131072 个标签。普通建筑累计 400000 格，模块累计 2000000 格，出口单独计数。空气和跳过的格子仍占体积。损坏文件已消耗的预算也要累计。
2. 用受检乘法计算 `Width × Height × Length`。按 `x + Width × (z + Length × y)` 逐格解码非负 VarInt，允许稀疏调色板。拒绝重复或未定义的编号、截断、溢出和多余数据。调色板最多 4096 项，编号须能表示为 `u16`。引擎内部的 `catalog/modules.rs::index` 改用了 Y 最快的次序，不能直接复用源索引。
3. 校验 `Pos` 是三个整数、在模板内且无重复。规范化 `Id/id`，清除旧 `x/y/z/Pos`。对只有 `Count` 的旧物品补 `count`，保留已有组件。PumpExplore 没有运行 DataFixer，也不导入剪贴板中的自由实体和群系。标出需在原平台另行转换的内容。
4. 区分可跳过的损坏剪贴板与整包错误。单个损坏文件可能被隔离，多份启用的同类剪贴板全部无法解码时整次失败。限额、文件读取、配置语法、克隆循环和出口组件错误不能靠跳过文件解决。检查重载摘要里的跳过项与不可用生成器。

## 容器、生物和出口

- 普通建筑用真实箱子或木桶。`[spawn]` 第二行指定生物。地牢房间里的告示牌会被移除，`[spawn]` 还可标记独立世界入口。`[chest]` 和 `[trapped_chest]` 指定使用生成器战利品表的箱子，模块中直接录制的箱子只保留原物品。
- `import/treasure/` 将组权重和组内物品权重分开归一化。合并 `lootify.json` 后核对附魔、堆叠上限和槽号。共享算法 `loot/mod.rs::Loot::fill` 只向空槽追加物品。延迟 `LootTable` 只用于没有现成物品的普通箱或陷阱箱，木桶不支持。缺表时先查内置预设和回退表，留意日志。
- `[pool:guards]` 配合 `spawnPoolSuffix: _easy` 引用 `spawn_pools/guards_easy.yml`。用 `mobs.encounters.aliases` 解析外部名称。记录不支持的模型、脚本和等级，映射物种不会移植这些能力。`[exit]` 第二、三行分别引用上行、下行组件，出口组件不能带刷怪标记。出口位置索引不会跨重启恢复。

## 波函数坍缩地牢（WFC）

1. 查 `import/modules/` 的 `startModule` 和 `cloneConfig`。起点列表限制起始房间，其他可用房间仍会参与拼接。多包共存时用不同的连接标签隔离主题。损坏房间还要检查替代房间能否覆盖它的连接和边缘。
2. 每层宽深为 `2 × radius − 1` 个单元，`minChunkY..=maxChunkY` 是相对层号且要包含 0。核对房间能否放进 `moduleSizeXZ × moduleSizeY × moduleSizeXZ`。中心层底面为锚点 Y 加 `floor(moduleSizeY / 2)`。`isWorldGeneration: true` 表示专用独立世界，排除在普通世界自然生成之外。
3. 起点保持原朝向。普通候选旋转时要一起转六面标签、局部坐标、方向属性、容器和标记。相对面普通标签区分大小写，`nothing` 允许空位，`world_border` 约束水平外墙。无解时依次查角房的两面外墙、上下边界、旋转限制、`noRepeat`、权重和回溯上限。
4. 共享算法 `wfc/` 求解布局，`dungeon/anchor.rs` 根据网格、种子和保护范围确定锚点。自然生成时 `crates/pumpexplore-worker/src/dungeon.rs` 只写本区块的 `Fragment`，虚空实例可跳过空气，地形内的通道必须挖空。对同种子、同配置的两份新世界改变访问顺序，先比较布局、出口与刷怪点，再比较重启后的实际方块。邻块装饰和后续更新可能改变材料。
