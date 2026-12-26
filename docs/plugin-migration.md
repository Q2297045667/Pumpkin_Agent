# 把现有 Rust 插件迁到 Pumpkin 0.3.1

先在原项目上选一条能重复执行的操作。以 [VEssentials 1.2.8](https://github.com/Q2297045667/VEssentials/tree/616e478f6cffb3438d2da5ad4863bc0a7fcc380a) 为例，控制台可用 `vessentials reload` 验证命令注册、权限和译文读取。登录后再用 `/back` 验证位置、世界与取消行为。保留旧组件、原始锁文件、配置和存档副本，便于比较及回滚。

## 1. 对齐宿主和依赖

| 核对项 | 本次目标 | 依据 |
| --- | --- | --- |
| Pumpkin 与 Rust SDK | `0.3.1+26.4.1-26.70`，提交 `7e06dabc2` | [工作区版本](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/Cargo.toml#L126) |
| 插件接口 | `pumpkin:plugin@0.2.1`，Rust 目标 `wasm32-wasip3` | [插件世界](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-wit/v0.2/plugin.wit)和[宿主加载器](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-wasm-host/src/runtime.rs#L335-L384) |
| Java 版 | 26.4.1，协议 779 | [目标版本](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-data/src/generated/packet.rs#L3-L6)和[协议映射](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-util/src/version.rs#L151) |
| 基岩版 | 1.26.70，协议 2259 | [服务端常量](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-world/src/lib.rs#L36-L37) |

原项目使用 `pumpkin-plugin-api = "=0.3.0"`，锁定的是 `0.3.0+26.4-26.70`。本次用官方 Git 提交取得配套 SDK，不依赖 crates.io 是否已经发布该版本。在原有 `[dependencies]` 中替换这一项，保留其他依赖和 `[lib]` 的 `crate-type = ["cdylib"]`。

```toml
pumpkin-plugin-api = { git = "https://github.com/Pumpkin-MC/Pumpkin.git", rev = "7e06dabc26eec3233cf2480e1c54fbecb8078135" }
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

第一次检查让 Cargo 按清单更新原锁文件。核对 SDK 的完整版本、Git 来源和提交，检查是否意外升级了其他依赖。后续构建使用 `--locked`。同一份源代码如需支持多个宿主，应分别记录 SDK 来源、实际导出版本和加载结果。

## 2. 沿实际调用路径修改

**已有 SDK 的项目。** 对照 [VEssentials 入口](https://github.com/Q2297045667/VEssentials/blob/616e478f6cffb3438d2da5ad4863bc0a7fcc380a/src/lib.rs#L39-L77)。保留 `PluginMetadata.name`、权限节点、命令、资源生成和存档格式。插件名决定宿主数据目录与配置覆盖项，改附件文件名不应导致服主丢失旧配置。

**手写 WIT 或 v0.1 的项目。** 先列出旧的命令、事件、任务、IPC 和导出函数。分批改用 [`Plugin` 和 `register_plugin!`](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-api/src/lib.rs)，注册成功后再移除对应的手写绑定。核对每个调用的同步和异步签名。只为升级插件时，直接使用 SDK 的生成结果。修改 Pumpkin 本身的 API 时才需要查阅 [API 编译器指南](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/tools/pumpkin-api-compiler/README.md)。

| 迁移场景 | 需要保留的行为 | 验收操作 |
| --- | --- | --- |
| [重载命令](https://github.com/Q2297045667/VEssentials/blob/616e478f6cffb3438d2da5ad4863bc0a7fcc380a/src/commands/reload.rs) | 在 `on_load` 中同步注册权限，再等待 `register_command(...).await`。命令处理器复核发送者权限。 | 分别用控制台、管理员和无权限玩家重载。修改译文再重载，格式错误时检查旧表仍可用。 |
| 带可选参数的创建命令 | 电梯创建命令在 `speed` 和可选的 `delay` 两个节点都挂 `.execute(...)`。省略参数时沿用旧默认值。 | 用相同名称分别测试省略延时、指定零延时和越界延时。每次恢复相同的初始数据，检查是否只执行一次。 |
| [交互与取消](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-api/src/events.rs#L200-L238) | 只读监听用 `blocking = false`。要阻止原版交互时用 `true`，先检查 `cancelled`。写回会移动事件记录，失败时按需重新读取。 | 让另一个插件先取消交互。主副手分别操作，确认没有重复选点、扣费或触发机关。 |
| [同世界与跨世界传送](https://github.com/Q2297045667/VEssentials/blob/616e478f6cffb3438d2da5ad4863bc0a7fcc380a/src/commands/teleport.rs#L26-L91) | 只有坐标的旧记录沿用当前世界。已有世界标识但目标未加载时保留记录。传送接口没有成功布尔值。该项目同世界检查坐标，跨世界检查目标世界并允许落点被改写。 | 测试旧坐标、跨世界、取消和其他插件改写目标。检查 `/back` 与别名 `/return`，确认传送被取消后不提示成功。 |
| [PumpGsit 偏好](https://github.com/Q2297045667/PumpGsit/blob/fef7550357f9d3e1469409aad4fe6d284de559fa/src/preferences.rs#L19-L39) | 旧表中的 UUID 表示偏离默认值。有效值为 `默认值 != 存在记录`。初始化前[检查 SQLite 表结构及日志文件](https://github.com/Q2297045667/PumpGsit/blob/fef7550357f9d3e1469409aad4fe6d284de559fa/src/storage/sqlite.rs#L17-L85)。 | 交叉测试默认开、默认关、有记录、无记录。在副本上切换两次偏好，重启并让旧插件读回。 |
| [PVault 联动](https://github.com/Q2297045667/PVault/tree/c485b521eeb56b38016765533de965be73024b15/examples/ipc-consumer) | Cargo 引入 `pvault-ipc`，运行时通过 `PluginMetadata.dependencies` 声明必需的提供方。初始化后再查询货币及精度。 | 在隔离服分别加载、移除和恢复提供方。确认余额查询失败时不会把错误当成零余额或重复扣款。 |

### 传送事件新增的字段

`PlayerTeleportEvent` 的基础记录仍含玩家、出发位置、目标位置和取消状态。需要朝向或原因时，先保留 `EventRef`，用 `event.get()` 读取基础记录，用 `event.teleport_details()` 读取 `yaw`、`pitch`、`cause`。在可写回调中通过 `event.set_teleport_details(details)` 修改扩展并处理失败。[事件定义](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-wit/v0.2/event.wit#L218-L235) · [SDK 扩展](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-api/src/generated/event_bindings.rs#L292)

同世界用 `player.teleport(pos, yaw, pitch, world).await`，跨世界用 `player.teleport_world(world, pos, yaw, pitch).await`。注意世界参数的位置。跨世界朝向传入 `None` 时，[宿主](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-host/src/player.rs#L1895-L1923) 会采用目标世界出生点的朝向。

## 3. 从组件检查到同服验证

接入[构建模板](../templates/wasm-plugin/README.md)，将 `CARGO_PACKAGE` 设为 `vessentials`，`PLUGIN_NAME` 设为 `VEssentials`。组件文件名可以和元数据名称不同。该提交的 `metadata()` 直接使用 `CARGO_PKG_VERSION`，接入 Nightly 或手动发布时，按模板第 4 步优先读取 `PUMPKIN_PLUGIN_VERSION`，确保加载版本与发布版本一致。以下操作只在测试服副本中进行。

```sh
bash .github/scripts/build.sh
(cd target/release-assets && sha256sum -c SHA256SUMS)
wasm-tools component wit --no-docs target/release-assets/VEssentials.wasm |
  grep -E '^  (export pumpkin:plugin/metadata|import wasi:)'
```

1. 将核对过的组件放进测试服的 `plugins/`，移走同名旧组件并保留备份。核对 `pumpkin.toml` 中 `[plugins]` 的 `enabled` 和按插件名设置的权限。启动日志应出现 `Loaded vessentials (1.2.8)`。使用其他发布版本时核对实际版本号。
2. 在控制台执行 `plugins` 和 `vessentials reload`。确认插件只加载一次，返回实际语言包数量。停止服务后，修改 `plugins/data/vessentials/lang/en_us.json` 中的 `reload.success` 并保留 `{count}`。
3. 重启同一个世界，重新执行命令。检查自定义文本和数量，确认配置未被覆盖。按原项目约定再验证旧存档和回滚。注册过命令的插件可能被宿主保留到重启，替换组件时要完整停服。[卸载逻辑](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-core/src/plugin/unload.rs#L75)

### 本次验证范围

使用 Rust 1.100.1，在 VEssentials 1.2.8 和一个电梯插件的独立副本上更新 SDK 与锁文件，保留业务代码。两者分别通过 8 项和 46 项库测试，完成 Clippy、Wasm 发布构建、`metadata@0.2.1` 检查和附件校验。

组件基于 `7e06dabc2` 的 SDK 构建。运行验证使用 [Nightly `42d29bf37`](https://github.com/Pumpkin-MC/Pumpkin/tree/42d29bf37)，其插件接口和加载器与目标提交一致。两个插件同服加载成功，控制台验证了帮助、仅限玩家操作的拒绝提示、语言包重载和重启后读取自定义译文。

另用临时插件加载[翻译模板](../templates/wasm-i18n/README.md)和[头颅示例](../.agents/skills/pumpkin-player-head/SKILL.md)，验证中英文查表、带签名和无签名的纹理属性写入物品后可原样读回。此检查不验证签名真实性或客户端渲染。上表中的客户端操作、旧库回滚、PVault 和 PumpGsit 联动仍须在目标服验证。
