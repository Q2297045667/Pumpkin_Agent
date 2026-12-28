---
name: pumpkin-npc-appearance
description: 迁移依赖玩家模型、皮肤或头颅的 Pumpkin NPC 与宠物插件。选择人偶、虚拟玩家、物品展示或装备路径，处理换肤、观察者同步和实体清理。
---

# 将外观应用到 NPC 和宠物

示例使用 [Pumpkin 正式版 `0.3.1+26.4.1-26.70`](../../../docs/plugin-migration.md)，对应 `pumpkin:plugin@0.2.1`。

先用原插件确认一次实际效果。记录模型是否有完整身体、谁能看见、是否按观察者变化、如何跟随和交互。分别保存 NPC 或宠物的实例 ID、主人 UUID、[皮肤来源](../pumpkin-skin-source/SKILL.md)及外观版本。多个实例可以共用一个纹理快照，不能共用实体身份。

## 按实际用途选接口

| 需要保留的效果 | 迁移路径与边界 |
| --- | --- |
| 菜单图标、浮空头颅、头颅造型的宠物 | 用[玩家头颅技能](../pumpkin-player-head/SKILL.md)创建物品。展示用 `EntityType::ItemDisplay`，点击区域按需单独创建 `EntityType::Interaction`。物品展示本身不处理跟随或点击。 |
| 给可以穿戴装备的实体戴头颅 | 通过 `entity.as_living()` 取得活体，检查原头部装备，使用 `set_equipment(EquipmentSlot::Head, Some(head)).await`。核对目标模型是否渲染该槽位，以及卸载时是否应归还装备。 |
| 狼、猫等实体宠物 | 保留驯服状态、主人、坐姿和原有寻路行为。需要额外外观时单独关联展示实体，随主体移动、传送和移除。不要把玩家纹理写进动物的自定义数据就当作换肤成功。 |
| 使用玩家模型的人形 NPC | 核对 `EntityType::Mannequin`。在下方参考版本中可生成该实体，核心有 `MannequinEntity::set_profile`，Wasm 未直接公开这个方法。生成实体、设置装备与应用全身皮肤是三项独立能力。 |
| 仅指定观察者可见的假玩家 | 评估下方按观察者发包的路径。生成 `EntityType::Player` 无法得到带连接和档案的在线玩家，GameTest 的模拟玩家也不能当作正式 NPC 接口。 |

## 把玩家头颅交给展示实体

例如，宠物头像跟随主人当前的服内皮肤。用 `owner.get_skin()` 读取属性，按来源策略检查并缓存。若配置指定固定纹理，直接使用对应快照。下面的函数接收已确认属于该宠物的展示实体和检查过的纹理，配合 [player_head.rs](../pumpkin-player-head/assets/player_head.rs) 使用。

```rust
use pumpkin_plugin_api::{EntityDisplayExt, player::PlayerSkin, world::Entity};

/// 更新已有展示实体，创建头颅失败时保留原物品。
async fn show_pet_head(entity: &Entity, skin: &PlayerSkin) -> Result<(), &'static str> {
    let display = entity.as_item_display().ok_or("目标不是物品展示实体")?;
    let head = player_head::player_head(skin).ok_or("头颅创建失败")?;
    display.set_item(Some(head)).await;
    Ok(())
}
```

`set_item` 消耗物品句柄。多个展示实体各自创建物品，缓存纹理数据即可。首次创建展示时，可用 `world.spawn_entity_with_uuid(EntityType::ItemDisplay, pos, id, yaw, pitch).await`，处理生成被取消时的 `None`。后续按世界和 UUID 查回原实体，避免每次刷新都生成一只宠物。

## 完整玩家模型

### 所有人可见的人偶

1. 对照[人偶实现](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-core/src/entity/decoration/mannequin.rs)和[世界接口](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/world.wit)。用 `world.spawn_entity_with_uuid(EntityType::Mannequin, pos, id, yaw, pitch).await` 创建独立实例，生成被取消时停止。能直接使用核心接口时，核对 `MannequinEntity::set_profile`。Wasm 的 `set_custom_data` 只写插件自定义数据。
2. 若部署允许插件执行控制台命令，可在测试服验证以下路径。通过 [`server.execute_command(command, pumpkin_plugin_api::server::CommandSender::Console).await`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/server.rs#L722-L729) 对本插件刚创建的人偶执行下列命令。命令不带开头的斜杠。

   ```text
   data merge entity <人偶 UUID> {profile:{properties:[{name:"textures",value:"<原始值>",signature:"<原始签名>"}]}}
   ```

3. 只使用已核实归属和类型的实例 UUID。用 SNBT 序列化器写档案，无签名时省略整个 `signature` 字段。不要把用户输入拼成命令或选择器。[这个版本的合并操作](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-core/src/command/commands/data.rs#L590-L608) 会替换整个 `profile`。更新已有档案时先保留其他字段，无法读取时不要覆盖。
4. 命令接口不返回执行结果。用测试服控制台的 `data get entity <人偶 UUID> profile` 核对写入，再检查首次显示、皮肤层、姿势、晚加入和重启。缺少写入能力时说明限制，保留原档案，不能将头颅展示当作完整玩家模型交付。

### 真实玩家和按观察者生成的虚拟玩家

- **真实玩家。** 仅在原功能明确要修改该玩家时使用 `player.set_skin(&skin)`。它只替换内存中的纹理属性，不负责持久化或主动刷新已见过该玩家的客户端。`set_skin_parts` 控制帽子、外套等图层。不要为 NPC 换肤而修改皮肤来源玩家或观察者的档案。[宿主实现](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/player.rs#L2569-L2609)
- **Java 版虚拟玩家。** 为每名观察者先注册带纹理的玩家资料，再用同一虚拟 UUID 和独立的运行时实体 ID 生成模型，补发朝向、皮肤层和装备。观察者晚加入、重新进入视距或切换世界后，按可见性重建该观察者的资料和实体。隐藏列表条目、移除资料和销毁实体是不同操作。逐包核对目标协议、[WIT](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/java-packets.wit)和[宿主序列化分支](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-wasm-host/src/generated_packets.rs)。此版本虽声明 `CPlayerInfoUpdate`，通用发送器却没有对应编码分支。需要原始包时使用目标版本的 Pumpkin 网络接口并验证接收结果，勿照搬其他版本的包号。
- **交互。** 纯包实体没有服务端实体记录。用观察者与运行时实体 ID 一起查找实例，核对所在世界、距离和权限。分别验证右键交互与攻击，不要假定两者都会触发同一个事件。基岩版需要独立验证皮肤、几何和交互，不能直接复用 Java 版发包流程。

### 核对旧插件使用的协议

[PumpGsit 的旧实现](https://github.com/Q2297045667/PumpGsit/blob/fef7550357f9d3e1469409aad4fe6d284de559fa/src/gameplay/pose/protocol.rs#L24-L48) 将主人的纹理和签名写入独立 UUID 的玩家资料，发包代码面向 Java 26.4（778）。当前目标是 26.4.1（779）。两者在 [WIT 版本映射](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-host/src/player.rs#L776-L779) 中都能显示为 `V264`。用 `server.get_minecraft_version()` 确认宿主目标，再核对连接实际协议和翻译插件。即使 [`PLAYER_INFO_UPDATE` 的包号](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-data/src/generated/packet.rs#L287) 仍为 72，也要逐项检查动作位、字段顺序、实体注册表和元数据索引。

## 刷新与清理

异步查询完成时，重新核对实例、世界、观察者和外观版本。宠物已经收回、NPC 已删除或来源已更换时丢弃过期结果。失败时沿用最近可用外观，不清空原装备。

## 用两个客户端测试

1. 让玩家甲召唤宠物或创建 NPC，玩家乙稍后进服。乙第一次看到的外观应符合插件设置。让乙走出视距再回来、切换世界再返回，最后断线重连，检查模型和皮肤有没有变。
2. 让甲换肤，乙观察宠物是否按设置跟着换肤。重启服务端，确认需要保存的宠物或 NPC 只出现一次。
3. 分别测试收回宠物、删除 NPC 和卸载插件。乙应该看不到已移除的模型，点击原位置也不应触发交互。检查服务端有没有残留的展示实体、交互区域、虚拟玩家资料或更新任务。

记录用过的客户端和协议版本，没测的标为“未测试”。
