//! Java 版纹理示例。只处理本地数据，不联网，也不验证签名的真实性。

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
use pumpkin_plugin_api::{player::PlayerSkin, uuid::Uuid};
use serde_json::Value;

const CDN: &str = "https://textures.minecraft.net/texture/";
const LEGACY_CDN: &str = "http://textures.minecraft.net/texture/";

/// 本示例只接受完整的 64 位十六进制纹理标识。
fn is_texture_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 仅识别固定前缀，后面的标识还须通过 is_texture_id。
fn cdn_id(url: &str) -> Option<&str> {
    url.strip_prefix(CDN)
        .or_else(|| url.strip_prefix(LEGACY_CDN))
}

/// 将固定的 CDN 地址或纹理标识转成无签名的装饰纹理，供允许该来源的头颅使用。
pub fn decoration(input: &str) -> Result<PlayerSkin, &'static str> {
    let id = cdn_id(input).unwrap_or(input);
    if !is_texture_id(id) {
        return Err("需要完整的 Minecraft 纹理标识或受支持的 CDN 地址");
    }
    let json = serde_json::json!({"textures": {"SKIN": {"url": format!("{CDN}{id}")}}});
    Ok(PlayerSkin {
        value: STANDARD.encode(json.to_string()),
        signature: None,
    })
}

/// 解析 Mojang 会话服务成功返回的档案。调用方先限制响应大小，再解析 JSON。
pub fn mojang_skin(id: &Uuid, profile: &Value) -> Result<Option<PlayerSkin>, &'static str> {
    let expected = id.to_string().replace('-', "");
    let actual = profile["id"].as_str().ok_or("档案缺少账号 UUID")?;
    if !actual.eq_ignore_ascii_case(&expected) {
        return Err("返回的账号 UUID 不匹配");
    }
    let properties = profile["properties"].as_array().ok_or("缺少属性列表")?;
    let mut matches = properties.iter().filter(|p| p["name"] == "textures");
    let Some(property) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err("档案包含多条纹理属性");
    }
    let value = property["value"].as_str().ok_or("缺少纹理值")?;
    let signature = match property.get("signature") {
        None => None,
        Some(s) => Some(s.as_str().ok_or("签名格式错误")?.to_owned()),
    };
    checked_skin(PlayerSkin {
        value: value.to_owned(),
        signature,
    })
    .map(Some)
}

/// 检查属性的大小、结构及所有纹理地址，保留原始 value 和可选签名。
pub fn checked_skin(skin: PlayerSkin) -> Result<PlayerSkin, &'static str> {
    if skin.value.len() > 32_767
        || skin
            .signature
            .as_ref()
            .is_some_and(|s| s.is_empty() || s.len() > 1024)
    {
        return Err("纹理属性长度不合法");
    }
    let bytes = STANDARD
        .decode(&skin.value)
        .or_else(|_| STANDARD_NO_PAD.decode(&skin.value))
        .map_err(|_| "纹理不是标准 Base64")?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "纹理不是 JSON")?;
    let textures = data["textures"].as_object().ok_or("缺少 textures")?;
    if !textures.contains_key("SKIN") {
        return Err("未提供皮肤");
    }
    for entry in textures.values() {
        let url = entry["url"].as_str().ok_or("缺少纹理地址")?;
        if !cdn_id(url).is_some_and(is_texture_id) {
            return Err("纹理地址不在示例允许范围内");
        }
    }
    Ok(skin)
}
