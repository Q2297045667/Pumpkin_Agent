//! 在主组件加载模板时解析调色板。仅缓存到本次宿主注册表快照失效为止。
use pumpkin_plugin_api::world;

/// 核对每个显式属性，允许宿主为未指定的属性补默认值。
pub fn checked_state(name: &str, properties: &[(String, String)]) -> Result<u16, String> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    for (i, (key, value)) in properties.iter().enumerate() {
        if key.is_empty() || value.is_empty() || properties[..i].iter().any(|(k, _)| k == key) {
            return Err(format!("{name} 的属性为空或重复 {key}={value}"));
        }
    }
    let id = world::resolve_block_state(name, properties)
        .ok_or_else(|| format!("无法解析方块 {name} {properties:?}"))?;
    let resolved = world::get_block_properties(id);
    if let Some((key, value)) = properties.iter().find(|p| !resolved.contains(p)) {
        return Err(format!("{name} 未保留属性 {key}={value}"));
    }
    Ok(id)
}
