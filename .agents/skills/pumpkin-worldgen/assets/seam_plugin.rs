//! 一次性测试世界专用。只在加载插件时给主世界添加一个装饰层。
use pumpkin_plugin_api::{Context, Plugin, PluginMetadata, Result, world::OverlayPhases};

struct SeamProbe;

impl Plugin for SeamProbe {
    fn new() -> Self {
        Self
    }

    fn metadata(&self) -> PluginMetadata {
        PluginMetadata {
            name: "SeamProbe".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            authors: vec!["Pumpkin_Agent".into()],
            description: "检查新区块接缝".into(),
            dependencies: vec![],
            permissions: vec![],
        }
    }

    /// 在建筑上限下方留出观察空间。插件卸载时由宿主移除此装饰层。
    async fn on_load(&self, ctx: Context) -> Result<()> {
        let world = ctx
            .get_server()
            .get_world_by_name("minecraft:overworld")
            .ok_or("未找到主世界")?;
        let floor = world
            .get_max_y()
            .checked_sub(8)
            .filter(|&y| y >= world.get_min_y())
            .ok_or("测试世界高度不足")?;
        let worker = include_bytes!(env!("SEAM_WORKER"));
        world
            .add_worldgen_worker(
                0,
                worker.to_vec(),
                floor.to_le_bytes().to_vec(),
                OverlayPhases::FEATURES,
            )
            .await?;
        Ok(())
    }
}

pumpkin_plugin_api::register_plugin!(SeamProbe);
