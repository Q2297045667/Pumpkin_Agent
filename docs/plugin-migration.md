# 把现有插件迁到 Pumpkin 最新的 API 接口

> 本文档是给那些仍然使用老版本 API 接口的 Pumpkin 插件快速迁移到最新的 Pumpkin API 的说明和示例。

以 [VEssentials 1.2.8](https://github.com/vyPal/VEssentials/commit/811f21089b235e6859fd30f5fb008039ad23b28d) 为例，升级前先备份旧组件、锁文件、配置和存档。在控制台运行 `vessentials reload`，看看能否重载语言包。
进服后用 `/back` 返回上一次传送前的位置，再试一次取消传送。

## 1. 确认服务端和依赖版本

- 先检查 [Pumpkin 最新正式版](https://github.com/Pumpkin-MC/Pumpkin/releases/latest) 的 API 版本，确认原项目使用的是 WIT 还是 Native 接口。
- 获取原有的插件版本和接口信息，检查是否拥有未完成的功能，如果有且 API 满足则询问使用者是否补全。
- 当最新的 WIT 满足原项目 Native 插件的全部需要的功能时询问使用者是否迁移至 WIT 接口。

原项目锁定的 [crates.io SDK `0.3.0+26.4-26.70`](https://docs.rs/pumpkin-plugin-api/0.3.0+26.4-26.70/pumpkin_plugin_api/) 对应 `pumpkin:plugin@0.2.0`。
在原有 `[dependencies]` 中替换这一项，保留其他依赖和 `[lib]` 的 `crate-type = ["cdylib"]`。

使用 [Pumpkin 正式版 `0.3.1+26.4.1-26.70`](https://github.com/Pumpkin-MC/Pumpkin/releases/tag/0.3.1%2B26.4.1-26.70) 的标签，配套 [WIT 接口](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/plugin.wit) 为 `pumpkin:plugin@0.2.1`。

```toml
pumpkin-plugin-api = { git = "https://github.com/Pumpkin-MC/Pumpkin.git", tag = "0.3.1+26.4.1-26.70" }
```

工作区把这一项放在根清单的 `[workspace.dependencies]`，成员使用 `pumpkin-plugin-api.workspace = true`。若某个 IPC 库仍引用另一份 SDK，先对齐来源和版本。分属两份 SDK 的同名资源类型无法直接互传。

```sh
# 在插件仓库根目录执行。工作区把包名替换成实际插件包。
pkg=vessentials
rustup target add wasm32-wasip3
cargo check -p "$pkg" --target wasm32-wasip3
git diff -- Cargo.toml Cargo.lock
cargo tree --locked -p "$pkg" --target wasm32-wasip3 | grep pumpkin-plugin-api
```

第一次检查让 Cargo 按清单更新原锁文件。核对 SDK 的完整版本、Git 来源和提交，检查是否意外升级了其他依赖。后续构建使用 `--locked`。
同一份源代码如需支持多个宿主，应分别记录 SDK 来源、实际导出版本和加载结果。

## 2. 修改插件代码

只升级 SDK 时沿用原项目布局和插件数据路径。需要同时拆分功能或合并多个插件时，按[项目文件结构](../AGENTS.md#项目文件结构)整理源码。若配置或数据位置有变，写清旧文件如何迁入新目录。

**已有 SDK 的项目。** 对照 [VEssentials 入口](https://github.com/vyPal/VEssentials/blob/master/src/lib.rs)。
保留 `PluginMetadata.name`、权限节点、命令、资源生成和存档格式。插件名决定宿主数据目录与配置覆盖项，改附件文件名不应导致服主丢失旧配置。

**手写 WIT 或 v0.1 的项目。** 先列出旧的命令、事件、任务、IPC 和导出函数。分批改用 [`Plugin` 和 `register_plugin!`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-api/src/lib.rs)，注册成功后再移除对应的手写绑定。
核对每个调用的同步和异步签名。只为升级插件时，直接使用 SDK 的生成结果。

### 传送事件新增的字段

`PlayerTeleportEvent` 的基础记录仍含玩家、出发位置、目标位置和取消状态。需要朝向或原因时，先保留 `EventRef`，用 `event.get()` 读取基础记录，用 `event.teleport_details()` 读取 `yaw`、`pitch`、`cause`。
注册监听器时将 `blocking` 设为 `true` 才可写入。在可写回调中通过 `event.set_teleport_details(details)` 修改扩展并处理失败。[事件定义](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-wit/v0.2/event.wit) · [SDK 扩展](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-api/src/generated/event_bindings.rs)

同世界用 `player.teleport(pos, yaw, pitch, world).await`，跨世界用 `player.teleport_world(world, pos, yaw, pitch).await`。
注意世界参数的位置。跨世界朝向传入 `None` 时，[宿主](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-plugin-host/src/player.rs) 会采用目标世界出生点的朝向。

## 3. 构建插件并在测试服运行

接入[构建模板](../templates/wasm-plugin/README.md)，将 `CARGO_PACKAGE` 设为 `vessentials`，`PLUGIN_NAME` 设为 `VEssentials`。
组件文件名可以和元数据名称不同。该提交的 `metadata()` 直接使用 `CARGO_PKG_VERSION`，接入 Nightly 或手动发布时，按模板第 5 步优先读取 `PUMPKIN_PLUGIN_VERSION`，确保加载版本与发布版本一致。以下操作只在测试服副本中进行。
该示例在模板使用的 Rust 1.100.1 下，需将 [home.rs](https://github.com/vyPal/VEssentials/blob/811f21089b235e6859fd30f5fb008039ad23b28d/src/commands/home.rs#L80) 的 `.or_insert_with(Vec::new)` 改为 `.or_default()` 并运行 `cargo fmt -p vessentials`，才能通过模板的 Clippy 检查。

```sh
bash .github/scripts/build.sh
(cd target/release-assets && sha256sum -c SHA256SUMS)
wasm-tools component wit --no-docs target/release-assets/VEssentials.wasm |
  grep -E '^  (export pumpkin:plugin/metadata|import wasi:)'
```

1. 将核对过的组件放进测试服的 `plugins/`，移走同名旧组件并保留备份。核对 `pumpkin.toml` 中 `[plugins]` 的 `enabled` 和按插件名设置的权限。启动日志应出现 `Loaded vessentials (1.2.8)`。使用其他发布版本时核对实际版本号。
2. 在控制台执行 `plugins` 和 `vessentials reload`。确认插件只加载一次，返回实际语言包数量。停止服务后，修改 `plugins/data/vessentials/lang/en_us.json` 中的 `reload.success` 并保留 `{count}`。
3. 重启同一个世界，重新执行命令。检查自定义文本和数量，确认配置未被覆盖。按原项目约定再验证旧存档和回滚。注册过命令的插件可能被宿主保留到重启，替换组件时要完整停服。[卸载逻辑](https://github.com/Pumpkin-MC/Pumpkin/blob/master/crates/pumpkin-core/src/plugin/unload.rs)

### 测试结果

两个插件能在同一台测试服上加载。控制台能查看命令帮助、重载语言包，执行仅限玩家使用的命令时会收到拒绝提示。重启后，自定义译文仍然生效。

另用临时插件加载[翻译模板](../templates/plugin-i18n/README.md)和[头颅示例](../.agents/skills/pumpkin-player-head/SKILL.md)。中英文译文都能查到。带签名和不带签名的纹理属性写入头颅后，都能原样读回。

