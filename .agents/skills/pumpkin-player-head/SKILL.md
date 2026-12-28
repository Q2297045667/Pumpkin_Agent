---
name: pumpkin-player-head
description: 把 Bukkit、Paper 或旧插件的 SkullMeta、SkullOwner 和自定义纹理迁移为 Pumpkin 玩家头颅。用于背包、菜单、装备、宠物展示和已放置的头颅方块。
---

# 迁移玩家头颅

示例使用 [Pumpkin 正式版 `0.3.1+26.4.1-26.70`](../../../docs/plugin-migration.md)，对应 `pumpkin:plugin@0.2.1`。

先判断来源是完整物品、已放置的方块，还是只有皮肤属性。读取 [SkullMeta](https://jd.papermc.io/paper/1.21.11/org/bukkit/inventory/meta/SkullMeta.html) 时检查玩家资料和旧 NBT，只有名称时再判断是否应查询。处理名称、UUID、旧版 `Value` / `Signature`、URL 或哈希时，先按[皮肤来源](../pumpkin-skin-source/SKILL.md)取得纹理和回退策略。

## 从皮肤创建新头颅

Rust Wasm 项目可将 [player_head.rs](assets/player_head.rs) 复制到 `src/` 并声明 `mod player_head;`。它只依赖 `pumpkin-plugin-api`。将来源检查通过的 `PlayerSkin` 传给 `player_head::player_head(&skin)`，返回 `Option<ItemStack>`。下面的示例同时使用皮肤来源技能中的 `skin_source` 模块。

```rust
use pumpkin_plugin_api::{ItemStack, Player, gui::Gui, player::PlayerSkin};

/// 用当前会话中的皮肤制作新头颅。
fn head_for(player: &Player) -> Result<ItemStack, &'static str> {
    let skin = player.get_skin().ok_or("玩家没有纹理属性")?;
    let skin = skin_source::checked_skin(skin)?;
    player_head::player_head(&skin).ok_or("宿主无法创建头颅")
}

/// 用旧记录中同一条纹理的 Value 和可选 Signature 填充菜单槽位。
async fn set_saved_head(
    gui: &Gui,
    slot: u32,
    value: String,
    signature: Option<String>,
) -> Result<(), &'static str> {
    let skin = skin_source::checked_skin(PlayerSkin { value, signature })?;
    let head = player_head::player_head(&skin).ok_or("宿主无法创建头颅")?;
    if slot >= gui.get_size().await {
        return Err("菜单槽位越界");
    }
    gui.set_item(slot, head).await;
    Ok(())
}
```

配置只有固定哈希或 CDN 地址时，可将 `head_for` 中读取和检查会话的两行换成 `let skin = skin_source::decoration(input)?;`，并改为接收 `input: &str`。已有 `Value` 和 `Signature` 时使用 `set_saved_head`，不要重新编码。创建失败时保留原槽位，按原插件约定选择普通头颅或返回错误。不要把失败得到的 `None` 直接交给会清空物品的设置方法。

## 迁移已有物品

- 新建装饰头颅时，示例把 `id = "minecraft:player_head"`、`count = 1` 和 `components` 放在物品根节点。`components["minecraft:profile"].properties` 是记录列表。每条纹理记录有 `name = "textures"`、原始 `value`，有签名才写 `signature`。它不创建虚构的玩家身份。
- 已有物品要保留原始数量、自定义名称、说明、音符盒音效和其他组件。用 `stack.to_nbt().await` 区分错误、空物品和有效树。只合并目标字段，再用 `ItemStack::from_nbt(&tree)` 还原并读回。WIT 的 `NbtEntry.value` 与 `ListTag` 存的是索引，合并两棵树时要重新映射。背包取出的是快照，确认槽位仍对应原物品后显式写回。
- 旧 `SkullOwner.Name` 和 `Id` 对应档案的 `name`、`id`，姓名不是物品显示名。将有效 UUID 按大端顺序拆为四个有符号 32 位整数，写成 `IntArray`。保留已有的其他属性、`texture`、`cape`、`elytra` 和 `model`。前三个字段是资源标识，不能填入纹理 URL。`model` 可为 `slim` 或 `wide`。资料缺失或冲突时保留旧记录，报告需要核对的键。
- 只复制同版本现成组件时，可从 `get_components().await` 选择 `DataComponent::Profile`，将其 `value` 原样交给 `set_component`。该接口读取**协议组件字节**，解码失败可能静默跳过。不要传入 JSON、NBT 或 Base64 文本字节。`set_custom_data` 只保存插件自定义数据。

## 放置头颅

正常放置会把物品的 `minecraft:profile` 应用到方块实体。修改已放置的头颅时，先核对区块已加载，且位置仍是玩家头颅或墙上的玩家头颅。读取 `world.get_block_entity_nbt(pos)` 返回的未命名 Java 二进制 NBT，保留根 `id = "minecraft:skull"` 和其他字段，合并根节点的 `profile` 后调用 `world.set_block_entity_nbt(pos, &bytes)`。写入成功后，再读一次 NBT，检查 `profile` 是否已更新。这里传递的字节与物品的 `NbtTree` 不通用。单独设置方块状态不会把物品纹理带过去。

## 测试

1. 准备两个头颅，一个带纹理签名，一个不带。先看菜单和背包里的贴图，再把头颅戴上或放进展示实体，让另一名玩家也看一下。
2. 把两种头颅分别放在地上和墙上。重新加载区块或重启服务端，检查贴图有没有变。单独记录基岩版客户端的显示效果。
3. 打掉头颅，检查掉落物的 `minecraft:profile` 和其他组件。对比放置前后的纹理值和签名，带签名的要原样保留，没签名的不要多出空签名。

相关源码见[物品接口](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/item_stack.rs#L631-L710)、[档案编码](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-data/src/data_component_impl/utility.rs#L1045-L1150)、[头颅方块实体](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-core/src/block/entities/skull.rs#L55-L153)和[方块实体读写](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/world.rs#L1833-L1946)。
