# Pumpkin 插件语言系统

> 给插件迁移和更新时使用的翻译模板，可用于使用 Wasm 和 Native API 的插件，文件驱动可免去添加新语言时直接对代码的修改。

将 [Rust 语言库](src/lib.rs) 随插件一起编译，服主就能在 `plugins/data/<插件名>/lang/` 添加语言、覆盖个别提示或调整回退规则。改完后通过插件的重载命令生效。玩家切换客户端语言后，下次发送消息就使用新语言。

语言库只在启动和显式重载时读文件。每个插件独立持有翻译快照，查询时没有文件访问和宿主翻译调用。普通文本由 Rust 直接返回，带颜色、原版译名或按键的消息由 [SDK 适配器](language.rs) 生成 Pumpkin 文本组件。

## 接入 Rust 插件

在目标插件的 Cargo 包目录中执行。已有语言模块时先核对差异，保留原来的路径、消息键和占位符。

```sh
template=/path/to/Pumpkin_Agent/templates/plugin-i18n
mkdir -p i18n
cp -Ri "$template/Cargo.toml" "$template/build.rs" "$template/src" "$template/lang" "$template/benches" i18n/
cp -i "$template/language.rs" src/language.rs
```

在插件 `Cargo.toml` 的 `[dependencies]` 中加入本地依赖。适配器与插件共用 [Pumpkin 正式版 SDK](../../docs/plugin-migration.md)（`pumpkin:plugin@0.2.1`）。

```toml
pumpkin-plugin-api = { git = "https://github.com/Pumpkin-MC/Pumpkin.git", tag = "0.3.1+26.4.1-26.70" }
pumpkin-plugin-i18n = { path = "i18n" }
```

1. 在 `src/lib.rs` 声明 `pub mod language;`。在 `Plugin::on_load` 注册命令和事件之前调用 `language::install(&ctx)?;`。插件自身的 `build.rs` 无需修改。
2. 要自动补文件，在 `PluginMetadata.permissions` 中声明 `pumpkin_plugin_api::permissions::FS_WRITE_DATA.into()` 并允许 `fs.write.data`。已有只读目录时，将适配器里 `Languages::install` 换为 `Languages::read_only`，保留 `FS_READ_DATA` 即可。两者都通过 `ctx.get_data_folder()` 获取数据目录。
3. 在插件源码中的 `i18n/lang/` 维护随版本分发的默认译文。[构建脚本](build.rs) 自动发现所有 `*.json`，其中 `en_us.json` 必须存在。将示例键和 `Demo` 前缀换成插件自己的内容。更新插件锁文件并用 `cargo check --target wasm32-wasip3` 核对依赖。
4. 在已有管理命令完成权限检查后调用 `language::reload()`。模板不注册命令，也不会重载插件的数据库、配置或游戏状态。


## 发送和重载

### 聊天消息与交互组件

在返回 `Result<_, String>` 的函数中可以这样生成一条消息。多个接收者可以共用 `catalog`，每人单独读取 `get_locale()`。延迟任务应在实际发送时读取语言和快照。

```rust
let catalog = language::snapshot()?;
let locale = player.get_locale();
let name = player.get_name();
let hint = language::component(&catalog, Some(&locale), "action.hint", &[("name", &name)]);
player.send_system_message(hint, true);
```

命令反馈通过 `sender.as_player().map(|p| p.get_locale())` 取得语言，传入 `client.as_deref()`。控制台传 `None`。普通文本或补全说明可以直接使用 `catalog.text(client.as_deref(), "command.denied", &[])`。它保留展开后的颜色码与客户端标签，游戏中显示这些格式请用 `component`。

### 热重载

把下面的函数放在插件命令模块中，在权限检查成功后调用。日志包含出错文件及原因，玩家只收到简短提示。

```rust
fn reload_language(sender: &pumpkin_plugin_api::command::CommandSender) -> Result<(), String> {
    use pumpkin_plugin_api::host::logging::{self, Level};

    let client = sender.as_player().map(|p| p.get_locale());
    let result = crate::language::reload();
    let catalog = crate::language::snapshot()?;
    let message = match result {
        Ok(count) => crate::language::component(
            &catalog, client.as_deref(), "reload.success", &[("count", &count.to_string())],
        ),
        Err(error) => {
            logging::log(Level::Warn, &error);
            crate::language::component(&catalog, client.as_deref(), "reload.failed", &[])
        }
    };
    sender.send_message(message);
    Ok(())
}
```

首次加载失败时 `install` 返回错误，可根据路径修复文件。重载期间查询仍可使用旧表。新表通过所有校验后才整体切换，已取得的快照继续表示原版本，下一次 `snapshot()` 可读到新版本。并发发起的第二次重载会收到忙碌错误。文件读取是同步操作，只在安装或管理操作中调用。

## 服主如何修改语言

首次启动补齐缺少的 [en_us.json](lang/en_us.json)、[zh_cn.json](lang/zh_cn.json) 和 [fallbacks.toml](lang/fallbacks.toml)。已有文件保持原样。要新增法语，可以在运行中的插件数据目录里创建 `lang/fr.json`，只写需要翻译的消息。

```json
{
  "command.ready": "Bienvenue, {name} !"
}
```

执行插件提供的语言重载命令后，`fr_ca` 玩家收到法语就绪提示。其他提示仍按各自的键查找。删除 `fr.json` 并重载，法语覆盖随之撤销。对内置语言，删除自定义键会恢复同语种的内置译文。

### 语言选择

```toml
default = "en_us"
client_language = true
prefix = "&7[&{brand}Demo&7] &r"

[families]
zh = "zh_cn"

[colors]
brand = "6"
primary = "a"
secondary = "#E0AAFF"
```

以 `zh-HK` 玩家为例，每条消息依次查找 `zh_hk → zh → zh_cn → default → en_us`，同语种内优先使用磁盘覆盖。全部缺失时返回键名。`families` 只跳转一次，目标语言必须存在。控制台从 `default` 开始查找。关闭 `client_language` 后所有人使用控制台的规则。

文件名忽略大小写，`-` 和 `_` 等价。避免同时放置 `fr-CA.json` 和 `fr_ca.json`。消息键忽略 ASCII 大小写，允许字母、数字及 `._-:`。值必须是 UTF-8 字符串。

### 参数与样式

| 模板写法 | 效果 |
| --- | --- |
| `{name}`、`{count}` | 命名参数可重排、重复。插入值按普通文本处理，缺参时保留占位符。 |
| `[P]` | 加载时展开为配置的 `prefix`。 |
| `&{primary}`、`&6`、`&#E0AAFF`、`&r` | 主题色可用单个十六进制数字或 `#RRGGBB`。支持十六色、RGB 和颜色重置。 |
| `<lang:key.sneak>` | 客户端翻译“潜行”动作名称。 |
| `<keybind:key.sneak>` | 客户端显示玩家实际绑定的按键。 |

`{` 和 `}` 用于占位符。语言包中与英语同名的消息须保留相同的参数名集合，外置英语也会和内置英语核对。错误 JSON、重复键、错误参数、无效回退目标或超限都会中止本次重载。请在控制台检查文件路径和原因。

每套语言表最多 256 个语种。单文件最多 256 KiB，磁盘文件合计最多 8 MiB，包含规则文件与启动时要补写的文件。单份 JSON 最多 4096 个键，每键最多 128 字节。前缀最多 128 字节，每条译文展开前后最多 16 KiB，最多 32 处参数、128 处参数与格式标记合计。展开后的正文和标记合计最多 16 MiB，此外还需要索引和快照占用的内存。

## 检查和测量

在原始模板目录按本机目标执行。测试使用临时目录，基准依赖示例中的中英文键。

```sh
cargo fmt --check
rustfmt --edition 2024 --check language.rs
cargo test
cargo clippy --all-targets -- -D warnings
cargo check --target wasm32-wasip3
cargo bench --bench lookup
```

[文件测试](tests/catalog.rs) 覆盖同语种补齐、按键回退、旧快照、删除、失败回滚、参数隔离和容量边界。[本机基准](benches/lookup.rs) 对照内存 HashMap 和字符串替换，预热后取 9 批、每批 20 万次的中位数。基准不含文件加载、SDK 调用或网络发包。适配器随目标插件一起编译，需要在目标插件中额外验证。

进服时让中英文玩家同时触发就绪提示，再让其中一人在游戏中切换语言。下一条提示应立即跟随新语言。修改潜行键后再次触发 `action.hint`，检查按键、动作名和颜色。把 `fr.json` 的 `{name}` 改成 `{player}` 执行重载，应报告错误并继续显示上一次成功加载的法语。
