//! 从插件数据目录读取中英文译文，由 Pumpkin 按接收者的语言查找消息。

use pumpkin_plugin_api::{
    Context, Player, TextComponent, command::CommandSender, common::Locale, i18n,
};
use std::{collections::HashMap, fs, path::Path};

const NAMESPACE: &str = env!("CARGO_PKG_NAME");

/// 宿主不返回 JSON 解析错误，先在插件内校验并报告出错的文件。
fn read_catalog(path: &Path) -> Result<String, String> {
    let json = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    sonic_rs::from_str::<HashMap<String, String>>(&json)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json)
}

/// 两份文件都通过检查后，再写入服务器共用的翻译表。
pub fn install(ctx: &Context) -> Result<(), String> {
    let dir = Path::new(&ctx.get_data_folder()).join("lang");
    let en = read_catalog(&dir.join("en_us.json"))?;
    let zh = read_catalog(&dir.join("zh_cn.json"))?;
    i18n::load_translations(NAMESPACE, &en, Locale::EnUs);
    i18n::load_translations(NAMESPACE, &zh, Locale::ZhCn);
    Ok(())
}

/// 按命名空间查找本插件的译文。
fn message(key: &str, locale: Locale) -> String {
    i18n::translate(&format!("{NAMESPACE}:{key}"), locale)
}

/// 玩家事件中按接收者当前的语言选择译文，再替换玩家名。
pub fn send_ready(player: &Player) {
    let locale = match player.get_locale().to_ascii_lowercase().as_str() {
        "zh_cn" | "zh-cn" => Locale::ZhCn,
        _ => Locale::EnUs,
    };
    let text = message("command.ready", locale).replace("{name}", &player.get_name());
    player.send_system_message(TextComponent::text(&text), false);
}

/// 命令处理器可以直接使用发送者的语言枚举，控制台默认使用英语。
pub fn send_denied(sender: &CommandSender) {
    let text = message("command.denied", sender.get_locale());
    sender.send_system_message(TextComponent::text(&text));
}
