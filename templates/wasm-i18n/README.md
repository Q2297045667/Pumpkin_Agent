# 文件驱动的 i18n 模板

将两份语言文件复制到 `plugins/data/<插件名>/lang/`，其中插件名取自插件元数据。每个文件是一份 UTF-8 的 JSON 对象，键对应插件里的提示，值是译文。不同的语言使用相同的键和占位符。[英语模板](lang/en_us.json) · [简体中文模板](lang/zh_cn.json)

## Rust Wasm 接入示例

在使用 `pumpkin-plugin-api` 的插件中加入依赖 `sonic-rs = "0.5.12"`。在 `Plugin::metadata()` 声明 `fs.read.data` 并在测试服授权。若插件还要创建或更新译文文件，再声明并授予 `fs.write.data`。
下面的示例适用于 Pumpkin Wasm API `0.2.0`。简体中文缺少某条译文时回退到英语，控制台也使用英语。两种语言都缺少的条目显示原键。

```rust
use std::{collections::HashMap, fs, path::Path};

type Messages = HashMap<String, String>;

fn read_catalog(path: &Path) -> Result<Messages, String> {
    let json = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
    sonic_rs::from_str(&json).map_err(|err| format!("{}: {err}", path.display()))
}

fn message<'a>(
    en: &'a Messages,
    zh: &'a Messages,
    locale: Option<&str>,
    key: &'a str,
) -> &'a str {
    let localized = match locale {
        Some("zh_cn") => zh.get(key),
        _ => None,
    };
    localized.or_else(|| en.get(key)).map_or(key, String::as_str)
}
```

在 `on_load` 中通过 `ctx.get_data_folder()` 找到数据目录，读取译文并将译文表保存在插件状态中。

```rust
let dir = std::path::PathBuf::from(ctx.get_data_folder()).join("lang");
let en = read_catalog(&dir.join("en_us.json"))?;
let zh = read_catalog(&dir.join("zh_cn.json"))?;
```

发送消息前，用玩家名替换 `{name}`。控制台调用 `message` 时为语言参数传入 `None`。

```rust
use pumpkin_plugin_api::TextComponent;

let text = message(&en, &zh, Some(&player.get_locale()), "command.ready");
let text = text.replace("{name}", &player.get_name());
player.send_system_message(TextComponent::text(&text), false);
```

修改语言文件后，重启服务端使译文生效。
