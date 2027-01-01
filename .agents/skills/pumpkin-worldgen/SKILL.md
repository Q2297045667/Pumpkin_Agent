---
name: pumpkin-worldgen
description: 为 Pumpkin 迁移 ChunkGenerator、BlockPopulator、地形、群系和新区块自然生成。用于选择 Wasm worker、叠加建筑、创建独立世界、排查种子与跨区块接缝，或追踪核心生成阶段。
---

# Pumpkin 世界生成

先用一组具体输入确定原行为。记录宿主版本、SDK 锁定提交、世界名与维度、种子、生成设置、区块坐标、首次生成还是已存盘。若原插件在玩家看到区块时才补建，确认是否确实要修改旧存档。加载、发送和生成区块是三种不同触发条件。

下列接口以[本指南的正式版](../../../docs/plugin-migration.md) `pumpkin:plugin@0.2.1` 为准。对其他版本查目标 [world.wit](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/world.wit) 和 [server.wit](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/server.wit) 的对应提交。worker 接口从 0.2.1 引入。

## 按世界的用途选择入口

| 原功能 | 实现与边界 |
| --- | --- |
| 保留原地形，在新区块增加建筑、矿物或装饰 | `world.add_worldgen_worker(priority, bytes, config, OverlayPhases::FEATURES).await`。每阶段先跑基础生成器，再按优先级从小到大跑叠加层，同值按注册顺序。超平坦世界拒绝叠加。 |
| 创建带生成器的新世界或打开未加载的存档 | `server.create_world_with_worker(name, dimension, seed, bytes, config, phases).await` 在首次生成前安装。已加载的同名同维度会报错。沿用存档种子传 `None`，显式种子会覆盖它。 |
| 更换运行中世界的基础生成器 | `world.set_worldgen_worker(bytes, config, phases).await` 保留叠加层，正在生成的区块只在剩余阶段切换。先评估新旧地形接缝。 |
| 维护旧式异步生成器 | [`ChunkGenerator`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-api/src/worldgen.rs) 经 `register_chunk_generator` 和 `set_chunk_generator` 接管生成。回调只有群系、噪声、表面、装饰，默认实现为空。不要用它给现有地形追加一层。 |
| 在已有区块粘贴或修复建筑 | 按[结构放置](../pumpkin-structure-placement/SKILL.md)分批写入。安装、移除或重载 worker 都不会重建已完成的区块。 |

## 选择生成阶段

[`HybridChunkGenerator`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-world/src/generation/generator/mod.rs) 的基础生成器通过 `GeneratorPhases` 分别路由 `Biomes → Noise → Surface → Carvers → Features`。`Vanilla` 运行原有阶段，`Skip` 跳过，`Custom` 调用同步 worker。自定义基础阶段需要对原版结果再加工时，先调用一次 `chunk.run_vanilla()` 并检查返回值。叠加层调用它总会得到 `false`。

- `vanilla_structures` 独立控制原版结构。即使跳过 Features 或自定义 Features 没有调用原版装饰，开启该选项仍可能放置结构。
- 原版结构选址看基础地形和群系。自定义 Noise 时用 `structure_surface` 返回最高实心方块的世界 Y，自定义 Biomes 时用 `structure_biome` 或 `structure_biome_id` 提供同一套群系判定。返回 `None` 会沿用原版估计。查询可能早于地形生成，不能依赖已生成的区块或叠加层修改。
- PumpExplore 的 `crates/pumpexplore/src/catalog/instance.rs` 是独立虚空地牢的例子。保留原版群系，跳过噪声、表面和雕刻，Features 使用自定义布局，关闭原版结构。普通世界的探险建筑只需要 Features 叠加层。

## 主组件和 worker 如何配合

1. Rust 主组件使用 `pumpkin-plugin-api` 和 `wasm32-wasip3`。加载时读取配置，校验模板、群系和方块状态，按世界名与维度筛选后序列化。参考 [结构资源导入与编译](../pumpkin-structure-import/SKILL.md)。把 worker 的字节嵌入组件，只部署主组件。
2. 独立的 `wasm32-unknown-unknown` 模块使用同一提交的 [`pumpkin-worldgen-api`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-worldgen-api/src/lib.rs)，实现 `WorldgenGenerator`，用 `register_worldgen_worker!` 导出。已有手写绑定时对照 [C ABI](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-worldgen-api/include/pumpkin_worldgen.h)。核心模块须导出 `memory` 和 `wg_generate_phase`，接收非空配置还需 `wg_alloc` 和 `wg_init`。它同步运行，不能调用主组件的 WASI 文件或异步 World 接口。
3. 选址时读取实际维度的 `get_min_y()` 和 `get_height()`。worker 的 `get_top_y_by_kind` 返回符合筛选条件的最高方块 Y，空列为最低 Y 减一。检查地表、液面、树叶和下界顶层的处理是否符合原规则。
4. 宿主复用多个实例。用种子、稳定的类别盐值和区域锚点确定布局，固定候选顺序。缓存只加速重复求解，清空后应得到相同布局。跨区块结构按同一锚点计算相交部分，[检查边界和写入归属](../pumpkin-structure-placement/SKILL.md)。不要等待邻块回调或用全局随机流决定下一个房间。
5. 加载时枚举 `get_all_worlds()`，用 `WorldInitEvent` 补接后建世界。按世界 UUID 记录返回的叠加层 ID，串行处理重载和新世界事件。先准备整套配置，再用 `world.remove_worldgen_worker(id).await` 移除自己的旧层，检查成功后再安装新层。安装失败时移除已装的新层，尝试恢复旧层并报告失败的世界。插件卸载时宿主会清除其叠加层。切换配置不会撤销已写入的区块。

[宿主的执行限制](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-wasm-host/src/worldgen_worker.rs)按实例限制线性内存，参考版本为 64 MiB。阶段耗尽执行预算会使该次调用失败，其他运行陷阱可能停用整个 worker。控制序列化配置、缓存和解压峰值，分别检查出错区块和后续区块。PumpExplore 的 12 MiB 限额只用于它自己的 `Region` 配置。

## 用跨四区块的平台验证

只用于一次性普通主世界。将 [主组件](assets/seam_plugin.rs) 和 [生成模块](assets/seam_worker.rs) 分别放到 Rust 2024 工作区的 `seam-plugin/src/lib.rs` 和 `seam-worker/src/lib.rs`。两个包都设置 `[lib]` 下 `crate-type = ["cdylib"]`。各自的 `[dependencies]` 中，前者使用 `pumpkin-plugin-api`，后者使用 `pumpkin-worldgen-api`，均取 `{ git = "https://github.com/Pumpkin-MC/Pumpkin.git", tag = "0.3.1+26.4.1-26.70" }`。新工作区先生成锁文件。以下命令在工作区根目录使用默认 Cargo 输出目录。

```sh
rustup target add wasm32-wasip3 wasm32-unknown-unknown
cargo build --locked --release -p seam-worker --target wasm32-unknown-unknown
export SEAM_WORKER="$PWD/target/wasm32-unknown-unknown/release/seam_worker.wasm"
wasm-tools validate "$SEAM_WORKER"
cargo build --locked --release -p seam-plugin --target wasm32-wasip3
plugin=target/wasm32-wasip3/release/seam_plugin.wasm
wasm-tools validate "$plugin"
wasm-tools component wit --no-docs "$plugin" | grep 'export pumpkin:plugin/metadata'
```

只装 `seam_plugin.wasm`。控制台可用 `forceload add -513 511 -511 513` 首次生成 X 从 −513 到 −511、Z 从 511 到 513 的区域，检查 `get_max_y() - 8` 高度有连续的 3×3 黄绿色混凝土，外围无延伸。四个区块分别贡献 1、2、2、4 格。移除本次新增的强加载用 `forceload remove -513 511 -511 513`。换一份同种子新世界反向接近，检查接缝和重启后的方块。这个示例只在加载时注册一次，生产插件还要处理后建世界和重载。

## 定位核心生成差异

查 Pumpkin 源码时从 `crates/pumpkin-world/src/` 的 `generation/mod.rs::get_world_gen_with_all_settings`、`chunk_system/generation_cache.rs::Cache::advance` 和 `chunk_system/chunk_state.rs::StagedChunkEnum` 开始。核心在 Biomes 和 Noise 之间建立结构起点及引用，Features 后还有 Lighting、Spawn 和 Full。按第一个不一致的阶段追踪高度、群系、方块和结构数据。

改动服务端时遵循该仓库的贡献技能和 `crates/pumpkin-world/AGENTS.md`。将 `generation/proto_chunk_test/` 与 `assets/tests/` 的原版样本对照，按改动筛选 `cargo test --locked -p pumpkin-world --lib stage_parity_hashes`、`cargo test --locked -p pumpkin-world --lib hybrid_` 或 `cargo test --locked -p pumpkin-wasm-host --lib worldgen_worker::tests`。插件验证另外记录新旧区块、世界过滤、失败重载、重复注册以及多人分散跑图时的耗时与峰值内存。
