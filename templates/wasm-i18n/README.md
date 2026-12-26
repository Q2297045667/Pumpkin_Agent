# 文件驱动的插件翻译

[language.rs](language.rs) 适用于 Pumpkin Wasm API `0.2.1`，已按 [Pumpkin `7e06dabc2`](https://github.com/Pumpkin-MC/Pumpkin/tree/7e06dabc2) 的 Rust SDK `0.3.1+26.4.1-26.70` 核对。插件启动时一次读取两份 JSON，交给宿主的 [i18n 接口](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-plugin-wit/v0.2/i18n.wit) 管理。发送消息时只查表，避免在事件中反复读文件。

## 接入已有插件

1. 将 [language.rs](language.rs) 复制到插件的 `src/`，在 `lib.rs` 声明 `mod language;`。沿用项目的 `pumpkin-plugin-api` 依赖，示例用 `sonic-rs = "0.5.12"` 校验 JSON。已有语言模块时保留原配置、语言文件和回退规则，按需合并示例。
2. 将 [en_us.json](lang/en_us.json) 和 [zh_cn.json](lang/zh_cn.json) 放入测试服的 `plugins/data/<插件名>/lang/`。插件名取自 `PluginMetadata.name`。两份文件都使用 UTF-8，每个键对应一个字符串。升级时保留服主修改过的译文，检查新增的键和占位符。
3. 将 `pumpkin_plugin_api::permissions::FS_READ_DATA.into()` 加入 `PluginMetadata.permissions` 并确认宿主允许 `fs.read.data`。需要自动写入缺失的文件时，`FS_WRITE_DATA` 已包含读取权限。Wasm 内通过 `ctx.get_data_folder()` 获取宿主挂载的 `data` 目录，不要拼接服务端路径。[数据目录挂载](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-wasm-host/src/runtime.rs#L507-L519)
4. 在 `Plugin::on_load` 中注册命令和监听器之前调用 `language::install(&ctx)?;`。示例要求两份文件均存在且格式正确，失败时返回含文件路径的错误。命名空间默认使用 Cargo 包名，确保在服务器内唯一，已有插件沿用原命名空间。

## 按接收者发送

| 调用位置 | 示例 | 接口区别 |
| --- | --- | --- |
| 收到玩家事件 | `language::send_ready(&player);` | `Player::get_locale()` 返回字符串。示例将 `zh_cn` 和 `zh-CN` 对应到 `Locale::ZhCn`，替换 `{name}` 后发送普通聊天消息。 |
| 命令权限检查失败 | `language::send_denied(&sender);` | `command::CommandSender::get_locale()` 直接返回 `Locale` 枚举。控制台默认使用 `Locale::EnUs`。 |

宿主将 `命名空间:消息键` 统一转成小写。找不到当前语言的条目时回退到英语，英语也缺失时返回小写的完整键。宿主按键合并译文，重新注册时删去的条目可能仍在内存中。修改文件后完整重启测试服。需要热重载时，可参考 [VEssentials 的语言表](https://github.com/Q2297045667/VEssentials/blob/616e478f6cffb3438d2da5ad4863bc0a7fcc380a/src/i18n.rs#L142-L177)，在插件内先读完并校验新表，成功后整体替换，失败时沿用旧表。[宿主的合并与回退逻辑](https://github.com/Pumpkin-MC/Pumpkin/blob/7e06dabc2/crates/pumpkin-util/src/translation.rs#L92-L135)

## 测试

1. 用名为 `Alex` 的账号进服，把客户端语言设为简体中文。触发就绪消息时应显示 `Alex 已就绪。`。切换到英语再试一次，应显示 `Alex is ready.`。用没有权限的账号执行命令，拒绝提示也应跟着客户端语言切换。
2. 在测试服的 `zh_cn.json` 里只删掉 `command.ready`，重启后用简体中文客户端再试。就绪消息应显示英语，拒绝提示仍是中文。
3. 把某条译文的值改成数字，重启后检查报错里有没有文件路径。恢复语言文件再重启，确认服主自己改过的译文还在。
