//! 测试世界专用。把跨四个区块的 3×3 平台分给各区块，只写本区块的部分。
use pumpkin_worldgen_api::{
    BlockEntry, WorldgenChunkBuffer, WorldgenGenerator, get_default_block_state,
    register_worldgen_worker,
};

const CENTER_X: i32 = -512;
const CENTER_Z: i32 = 512;
const SIDE: i32 = 16;

struct SeamWorker {
    floor: Option<i32>,
    state: Option<u16>,
}

impl WorldgenGenerator for SeamWorker {
    /// 主组件传入世界 Y 的四字节小端表示。
    fn new(_seed: u64, config: &[u8]) -> Self {
        Self {
            floor: config.try_into().ok().map(i32::from_le_bytes),
            state: get_default_block_state("minecraft:lime_concrete"),
        }
    }

    /// 在每个相交区块独立计算局部坐标，不访问邻块或共享进度。
    fn generate_features(&mut self, chunk: &WorldgenChunkBuffer) {
        let (Some(y), Some(state)) = (self.floor, self.state) else {
            return;
        };
        let offset = i64::from(y) - i64::from(chunk.get_min_y());
        if !(0..i64::from(chunk.get_height())).contains(&offset) {
            return;
        }

        let (cx, cz) = (chunk.get_x(), chunk.get_z());
        let mut blocks = Vec::new();
        for x in CENTER_X - 1..=CENTER_X + 1 {
            if x.div_euclid(SIDE) != cx {
                continue;
            }
            for z in CENTER_Z - 1..=CENTER_Z + 1 {
                if z.div_euclid(SIDE) == cz {
                    blocks.push(BlockEntry::new(
                        x.rem_euclid(SIDE) as u8,
                        y,
                        z.rem_euclid(SIDE) as u8,
                        state,
                    ));
                }
            }
        }
        if !blocks.is_empty() {
            chunk.set_blocks_batch(&blocks);
        }
    }
}

register_worldgen_worker!(SeamWorker);
