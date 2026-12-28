---
name: pumpkin-skin-source
description: 迁移 Pumpkin 插件的玩家皮肤来源。处理在线玩家、名称或 UUID 查询、代理与外置登录、textures 属性、纹理地址或哈希、PNG 和第三方皮肤服务，供头颅、NPC 和宠物共用。
---

# 解析玩家皮肤来源

示例使用 [Pumpkin 正式版 `0.3.1+26.4.1-26.70`](../../../docs/plugin-migration.md)，对应 `pumpkin:plugin@0.2.1`。

先找到原插件真正取值的位置。沿着配置或存档追到 `PlayerProfile`、`GameProfile.properties`、皮肤服务或发包代码，判断用户要的是**固定外观**还是**跟随玩家换肤**。例如，宠物主人可以是 A，皮肤来自 B，旧记录还可能保存了 B 过去的皮肤。三者不能混用。

## 选择读取路径

| 原插件持有的数据 | 迁移方法 |
| --- | --- |
| 在线玩家或事件中的玩家 | 直接调用 `player.get_skin()`。只有名称或 UUID 时，用 `server.get_player_by_name(name)` 或 `server.get_player_by_uuid(id)` 找在线玩家。两个查询都可能返回 `None`。 |
| 已有 `textures` 属性或皮肤库快照 | 优先保留指定快照。从 `properties` 中按 `name == "textures"` 选取同一条记录的 `value` 和可选 `signature`。旧头颅的 `SkullOwner.Properties.textures[]` 常用 `Value` 和 `Signature`。有多条时沿用原插件的选择规则。 |
| Java 正版账号名或 UUID | 仅在原功能需要查询当前皮肤时走下方账号查询。仅有玩家名时还要考虑改名。Pumpkin 的用户缓存只提供身份映射，无法还原历史纹理。 |
| 代理转发、外置登录或换肤插件 | 先读当前会话。若换肤插件只修改发给观察者的数据包，`get_skin()` 可能仍返回原皮肤，需从原提供方获取对应观察者看到的外观。把提供方和账号标识一起保存。离线 UUID、基岩版 XUID、NPC 实例 UUID 不能充当 Mojang 账号 UUID。 |
| 头颅库编号、纹理哈希或 URL | 先区分服务的条目 ID 和 Minecraft CDN 的纹理标识。按库的接口解析条目。只有明确允许无签名装饰纹理时，才把受信的皮肤地址写成 `{"textures":{"SKIN":{"url":"…"}}}`，将 UTF-8 JSON 编成标准 Base64 一次。 |
| PNG 文件、头像预览或第三方图片链接 | 头像裁剪图缺少全身贴图。保留原文件和模型设置，使用原有资源包或经允许的皮肤服务取得目标端可用的纹理。不要自动上传图片，也不要把 PNG 的 Base64 填入 `value`。 |

## 账号查询与权限

下列路径取自 [Pumpkin 的档案查询实现](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-core/src/net/authentication.rs#L283-L444)。使用外置认证时核对其配置和返回结构，避免将私服身份发给其他服务。

1. 只有 Java 正版名时，校验名称并按单个路径段编码，向 `https://api.mojang.com/users/profiles/minecraft/{username}` 发起 GET。读取 `id` 和当前名称。已有可信正版 UUID 时跳过这一步。
2. 解析 UUID，去掉连字符后请求 `https://sessionserver.mojang.com/session/minecraft/profile/{uuid}?unsigned=false`。比对返回的 `id` 与所查 UUID，按名称提取 `properties` 里的纹理。需要签名时仍须检查返回结果。账号查询不需要玩家密码、会话令牌或登录握手。
3. Native 能访问对应核心接口时，核对 `lookup_profile_by_name` 和 `fetch_profile_by_uuid` 的签名与认证配置。Wasm API `0.2.1` 没有导入这两个函数。使用 WASI HTTP 时在插件元数据声明 [`http.outbound`](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-api/src/permissions.rs#L31-L35)，确认部署端已授权。`network.outbound` 不能替代该权限。仅用会话或本地快照时无需为此申请网络权限。

查询只访问配置认可的服务，限制响应大小、并发、超时和重试。禁用重定向或逐跳复核目标。不要按玩家输入或解码出的 URL 直接向任意地址发请求。避免在 tick、登录阻塞回调或每次渲染时联网。

## 交给调用方

[PlayerSkin](https://github.com/Pumpkin-MC/Pumpkin/blob/07c5eb107981e8d8128d55bffa96ed9d1b480b6d/crates/pumpkin-plugin-wit/v0.2/player.wit#L118-L124) 只有 `value` 和可选的 `signature`。解码副本用于检查 `textures.SKIN.url`、`metadata.model` 和披风等字段。原值逐字保留，重排 JSON、改 URL 或重新编码后不能沿用旧签名。有签名字段不代表已验证来源。需要可信签名时交给目标环境的验证机制，失败时不得静默降级。[Paper 的纹理修改语义](https://jd.papermc.io/paper/1.21.11/org/bukkit/profile/PlayerTextures.html)

Rust Wasm 可将 [skin_source.rs](assets/skin_source.rs) 放到插件的 `src/`，声明 `pub mod skin_source;`。依赖为项目锁定的 `pumpkin-plugin-api`、`base64 = "0.22"` 和 `serde_json = "1"`。示例仅允许 `textures.minecraft.net/texture/` 下 64 个十六进制字符的标识，兼容已有 HTTP 和 HTTPS 地址。旧短标识或自建 CDN 需要按原来源另行适配。示例不联网、不验签。

```rust
use pumpkin_plugin_api::{Player, player::PlayerSkin};

/// 区分没有纹理和纹理未通过检查。
fn session_skin(player: &Player) -> Result<Option<PlayerSkin>, &'static str> {
    player.get_skin().map(skin_source::checked_skin).transpose()
}
```

- 已核对状态码和响应大小的 Mojang 会话档案可用 `skin_source::mojang_skin(&id, &profile)` 读取。传入查询时使用的 SDK `Uuid` 和响应的 `serde_json::Value`。示例要求返回无连字符的同一 UUID，拒绝重复的纹理属性。不要传入第一步的名称查询结果。
- 两种读取方法返回的 `Ok(Some(skin))` 可交给外观代码。`Ok(None)` 表示当前没有纹理属性。`Err` 表示数据不符合本例策略。旧配置保存的是固定哈希或 CDN URL 时，调用 `skin_source::decoration(input)`，结果不含签名。

## 共用查询与失败回退

- NPC、宠物和菜单共用一个解析入口。若原插件对外提供查询接口，沿用其版本约定。请求带来源、账号或固定引用、是否要求签名，按观察者换肤时另带观察者 UUID。响应返回纹理原值、可选签名、来源和获取时间，注明是否使用旧值。让调用方在自己的宿主上下文里创建物品或实体。
- 另存来源类型、提供方、原始引用、解析出的账号 UUID、快照或跟随策略、获取时间和最近成功值。固定快照不随玩家改皮。动态查询按提供方和账号合并并发请求，限制缓存大小与有效期。不要跨提供方、可见范围或签名要求复用结果。
- 区分未找到、无皮肤、拒绝访问、格式不符和暂时失败。对 204/404 短暂缓存未命中，429 遵循服务端退避提示，超时或 5xx 保留可用旧值。无旧值时按原行为显示默认外观或提示失败。记录来源与原因，不打印完整属性、签名或凭据。

## 测试

- 保存一份带签名的皮肤再读回来，逐字比较 `value` 和 `signature`。用固定纹理地址制作装饰头颅时，检查它没有签名。
- 试一份只有披风的档案和一个域名不在允许列表里的地址。两者都不应当作可用皮肤。再用同名的离线玩家和正版账号测试，检查有没有串用缓存。
- 连续换两次皮肤，让第一次查询最后返回。宠物应该显示第二次换上的皮肤。
- 模拟服务端限流，再断网重启。已有缓存时应保留上次的皮肤。没有缓存时，按原插件的做法显示默认外观或提示失败。
