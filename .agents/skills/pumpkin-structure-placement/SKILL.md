---
name: pumpkin-structure-placement
description: 在 Pumpkin 放置、迁移或排查原版结构、Jigsaw、NBT 模板和插件建筑。区分 /place、生成阶段模板粘贴和已有世界的分批写入，处理坐标、旋转、区块边界、容器与实体。
---

# Pumpkin 结构放置

先取得一个带方向方块、容器或实体的样本，记录输入格式、目标世界、锚点含义、旋转中心和覆盖规则。要复现原版自然选址、生成时加建筑、管理员手动粘贴，分别按下表选入口。示例以 [Pumpkin 0.3.1 + WIT 0.2.1](../../../docs/plugin-migration.md) 为准。

| 需要完成的操作 | 从哪里开始 |
| --- | --- |
| 复现原版的分布、部件、地形适配或 `/locate` | 查下面的结构起点与引用。单独粘贴方块不会创建这些记录。 |
| 测试已注册的模板或结构 | 用 [`/place` 命令](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-core/src/command/commands/place.rs) 的 `template`、`structure`、`jigsaw` 或 `feature` 分支。 |
| 在新区块写入模板 | 用[世界生成技能](../pumpkin-worldgen/SKILL.md)接入 Features，使用 `WorldgenChunkBuffer`。 |
| 在玩家指定的位置放置、修复或补建 | 使用主组件的 [`World` 接口](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/world.wit)分批操作。Sponge `.schem`、TOML 或模块包先按 [结构导入技能](../pumpkin-structure-import/SKILL.md)解码。 |

## 校准模板与坐标

- 原版结构文件是带根名称字段的 Java NBT。检查 `size`、`palette` 或 `palettes`、`blocks` 和 `entities`。每格 `state` 引用调色板序号，`pos` 是模板局部坐标，`nbt` 可携带方块实体。对照[模板解析器](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-world/src/generation/structure/template/structure_template.rs)检查 `id/properties` 与旧 `Name/Properties`。此版本 worker 读取 `sync_legacy_fields` 从第一份调色板生成的方块列表。需要指定变体时，在交给 worker 前选定调色板。
- 单独解析时保存资源名和属性。主组件可把 [palette.rs](assets/palette.rs) 放入 `src/` 并声明 `mod palette;`，调用 `palette::checked_state("minecraft:chest", &[("facing".into(), "south".into())])?`。该例只依赖 `pumpkin-plugin-api`。[宿主解析器](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/world_blocks.rs)可能过滤未知属性，需反查显式键值。不要跨版本持久化状态数字 ID。
- 区块坐标用 `x.div_euclid(16)`，局部坐标用 `x.rem_euclid(16)`，Z 同理。例如世界 X = −1 在区块 −1 的局部 X = 15。Y 始终用世界高度。先用加宽或受检运算计算完整包围盒，再检查世界边界和 `[min_y, max_y)`。
- 原版模板在局部坐标先镜像、再绕枢轴旋转。绕零点顺时针 90° 时，方块 `(x,z) → (-z,x)`，连续实体坐标 `(x,z) → (1-z,x)`。若输入锚点指旋转后的最小角，先变换四角、求最小值，再平移到目标。同步变换状态、方块实体位置、生物朝向、连接面和出口。已在插件中预旋转的内容传 `None` 旋转和镜像，避免重复变换。

## 在生成阶段放置

[worker 宿主](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-wasm-host/src/worldgen_worker.rs)的 `chunk.place_structure_nbt(dx, y, dz, bytes, rotation, mirror)` 接受 gzip 或未压缩的原版结构 NBT，解压后上限 4 MiB。普通 WIT `World` 没有这个整座粘贴方法。

1. `dx/dz` 从中心区块的最小 X/Z 算起，模板绕局部零点变换。中心区块的 X/Z 范围是 `0..16`。Features 中先查 `has_neighbor_access()`，可访问范围至多为 `-16..32` 的 3×3 区块。已完成的邻块可能可读却不可写。预检要覆盖旋转后的每格及高度。
2. `Ok(n)` 表示实际写入的方块数。越界、无效状态和 `structure_void` 可能被跳过，普通空气会清空原方块。比较预期可写格数，另查实体和容器。该路径不会自动执行完整的 Jigsaw 拼接和处理器链。
3. 大建筑从同一布局按各区块的半开范围裁剪。每个区块只写自己的片段，方块实体按所属格分配，生物按标记归属一次。批写用 `set_blocks_batch` 或 `set_neighbor_blocks_batch`。PumpExplore 的 `pumpexplore-worker/src/batch.rs` 会先刷新主体方块的写入缓冲，再提交仅含方块实体及其所属方块和生物的稀疏模板。后续调用返回错误不代表前面的写入已撤销。

## 在已有世界分批放置

以 PumpExplore 的 `crates/pumpexplore/src/placement/{prepare,mod,blocks,retry}.rs` 为例。套用到其他插件前核对原有权限、领地、替换策略、取消行为和方块更新要求。

1. 先检查完整范围、冲突和写入预算。按世界 UUID、模板快照、最小角、游标和随机状态保存任务，下一批重新获取世界。`is_chunk_generated` 和 `is_chunk_loaded` 含义不同。缺块时按约定 `load_chunk(cx, cz, generate).await`，允许创建新区块才传 `true`。预检与加载也要计入每刻预算。
2. 写入前再次检查玩家改动和已有方块实体。`world.set_block_state(pos, state, flags).await` 没有成功布尔值。写后确认区块仍加载，再读回材料和关键属性。未加载时读到的空气不能证明清空成功。按需容许围栏连接更新，朝向或含水状态丢失应报告。PumpExplore 使用 `NOTIFY_LISTENERS | FORCE_STATE | SKIP_DROPS`，需要邻居更新的功能另行核对。
3. 写入中途卸载时，限次重试当前格。已是目标状态就跳过方块写入，仍是写前状态才重试，出现第三种状态就停下报告冲突。分别记录方块、容器和生物的进度，避免重放战利品或刷怪。
4. 确认目标方块后调用 `world.set_block_entity_nbt(pos, &bytes)`，使用含有效 `id` 的**无名根 Java NBT**，检查结果并读回。宿主按目标位置重写 `x/y/z`。[读写实现](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/world.rs#L1833-L1946)与整座结构文件的编码有别。最后生成生物，处理 `spawn_entity_with_uuid(...).await` 被取消的 `None`。中断时报告已写范围和失败位置，恢复用同一时间点的世界与插件数据备份。

## 区分命令与自然生成

- 数据包的 `data/<namespace>/structure/<path>.nbt` 经 `pumpkin-core/src/data/datapack/structure_loader.rs` 注册到 `pumpkin-world/src/generation/structure/template/cache.rs`。动态模板走 gzip 读取。`/place template` 接收模板名和可选位置，本版本固定无旋转。`/place structure` 查结构键，`/place jigsaw` 查池、目标与深度，`/place feature` 查地物。模板注册本身不会加入自然分布。
- 从 `crates/pumpkin-world/src/generation/` 追踪 `structure/placement.rs::should_generate_structure` 的候选判定、`proto_chunk.rs` 的 `set_structure_starts_in` 与 `set_structure_references_in`，再看 `generate_features_and_structure` 或 `generate_structures` 中的 `generate_structure_step`。起点正确而邻块缺件时，核查引用、部件包围盒与当前区块裁剪。`cargo test --locked -p pumpkin-world --lib structure_starts_dump` 对照原版起点样本，最终方块和实体仍要单独检查。

## 验证一次写入

在一次性测试世界，确保目标范围已加载。可在控制台用 `forceload add 8 8` 加载区块 (0,0)，等加载后执行 `place template minecraft:igloo/top 1 155 1`，再用 `execute if block 4 155 4 minecraft:snow_block` 检查实际落点。只移除测试新增的强加载，命令为 `forceload remove 8 8`。控制台成功回显不足以证明落盘。

另用含箱子、楼梯和生物标记的非对称模板测试四个转角、镜像、负坐标和跨区块边缘。实测中途卸载、目标已有箱子、邻格被编辑和重新登录。重启后核对方向、箱子槽位、方块实体坐标、实体数量与接缝。
