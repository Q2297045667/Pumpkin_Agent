//! 将本文件复制到插件的 src/，沿用插件已有的 Pumpkin SDK。

use pumpkin_plugin_api::{
    Context, Player, TextComponent,
    command::CommandSender,
    common::{NamedColor, RgbColor},
};
use pumpkin_plugin_i18n::{Catalog, Color, Languages, Part};
use std::{
    path::Path,
    sync::{Arc, OnceLock},
};

static LANGUAGES: OnceLock<Languages> = OnceLock::new();

/// 在 on_load 注册命令前安装语言包。只读部署可改用 Languages::read_only。
pub fn install(ctx: &Context) -> Result<(), String> {
    let languages = Languages::install(Path::new(&ctx.get_data_folder()))?;
    LANGUAGES
        .set(languages)
        .map_err(|_| "Language packs already installed".to_owned())
}

/// 初始化失败时向调用者报告错误，避免在事件回调中读文件。
fn languages() -> Result<&'static Languages, String> {
    LANGUAGES
        .get()
        .ok_or_else(|| "Language packs not installed".to_owned())
}

/// 在命令处理器完成权限检查后调用，失败时旧版译文继续生效。
pub fn reload() -> Result<usize, String> {
    languages()?.reload()
}

/// 同一批广播可共用一份快照，每位接收者单独选择语言。
pub fn snapshot() -> Result<Arc<Catalog>, String> {
    Ok(languages()?.snapshot())
}

/// 解析模板中的颜色和客户端标签。参数始终是纯文本，即使含有颜色码或标签。
pub fn component(
    catalog: &Catalog,
    client: Option<&str>,
    key: &str,
    args: &[(&str, &str)],
) -> TextComponent {
    let Some(template) = catalog.message(client, key) else {
        return TextComponent::text(key);
    };
    if !template.is_rich() {
        return TextComponent::text(&template.render(args));
    }

    let mut root = TextComponent::text("");
    let mut color = None;
    for part in template.parts(args) {
        match part {
            Part::Literal(text) | Part::Argument(text) => root = append(root, text, color),
            Part::Color(code) => color = code,
            Part::Translate(key) => {
                root = root.add_child(paint(TextComponent::translate(key, vec![]), color));
            }
            Part::Keybind(key) => {
                root = root.add_child(paint(TextComponent::keybind(key), color));
            }
        }
    }
    root
}

/// 只给子组件上色，确保 &r 后面的文本不会继承上一段的颜色。
fn paint(child: TextComponent, color: Option<Color>) -> TextComponent {
    match color {
        Some(Color::Palette(index)) => child.color_named(COLORS[index as usize]),
        Some(Color::Rgb([r, g, b])) => child.color_rgb(RgbColor { r, g, b }),
        None => child,
    }
}

/// 空片段无需创建宿主资源。
fn append(root: TextComponent, text: &str, color: Option<Color>) -> TextComponent {
    if text.is_empty() {
        root
    } else if color.is_some() {
        root.add_child(paint(TextComponent::text(text), color))
    } else {
        root.add_text(text)
    }
}

const COLORS: [NamedColor; 16] = {
    use NamedColor::*;
    [
        Black,
        DarkBlue,
        DarkGreen,
        DarkAqua,
        DarkRed,
        DarkPurple,
        Gold,
        Gray,
        DarkGray,
        Blue,
        Green,
        Aqua,
        Red,
        LightPurple,
        Yellow,
        White,
    ]
};

/// 玩家切换语言后，下次发送时重新读取客户端设置。
pub fn send_ready(player: &Player) {
    if let Ok(catalog) = snapshot() {
        let message = component(
            &catalog,
            Some(&player.get_locale()),
            "command.ready",
            &[("name", &player.get_name())],
        );
        player.send_system_message(message, false);
    }
}

/// 从玩家取原始语言代码，控制台使用配置中的默认语言。
pub fn send_denied(sender: &CommandSender) {
    if let Ok(catalog) = snapshot() {
        let client = sender.as_player().map(|player| player.get_locale());
        let message = component(&catalog, client.as_deref(), "command.denied", &[]);
        sender.send_system_message(message);
    }
}
