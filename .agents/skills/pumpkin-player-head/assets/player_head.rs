//! 从已通过来源策略检查的 Java 版纹理创建装饰头颅，不修改在线玩家。

use pumpkin_plugin_api::{
    ItemStack,
    common::{NbtEntry, NbtTag, NbtTree},
    player::PlayerSkin,
};

/// 创建一个新头颅。宿主拒绝物品数据时返回 None。
pub fn player_head(skin: &PlayerSkin) -> Option<ItemStack> {
    ItemStack::from_nbt(&head_nbt(skin))
}

/// NbtEntry.value 和 ListTag 的元素都是 tags 中的索引。
fn head_nbt(skin: &PlayerSkin) -> NbtTree {
    use NbtTag::{Compound, Int, ListTag, StringTag};

    // 先写子节点，再用返回的索引组装父节点。这个固定结构最多有 10 个节点。
    let mut tags = Vec::with_capacity(10);
    let mut add = |tag| {
        let index = tags.len() as u32;
        tags.push(tag);
        index
    };
    let entry = |key: &str, value| NbtEntry {
        key: key.into(),
        value,
    };
    let mut property = vec![
        entry("name", add(StringTag("textures".into()))),
        entry("value", add(StringTag(skin.value.clone()))),
    ];
    if let Some(signature) = &skin.signature {
        property.push(entry("signature", add(StringTag(signature.clone()))));
    }
    let textures = add(Compound(property));
    let properties = add(ListTag(vec![textures]));
    let profile = add(Compound(vec![entry("properties", properties)]));
    let components = add(Compound(vec![entry("minecraft:profile", profile)]));
    let id = add(StringTag("minecraft:player_head".into()));
    let count = add(Int(1));
    let root = add(Compound(vec![
        entry("id", id),
        entry("count", count),
        entry("components", components),
    ]));
    NbtTree { root, tags }
}
