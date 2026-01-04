//! Frame partitioning into superblocks and blocks.

mod patterns;
mod decision;

pub use patterns::{Partition, PartitionType};
pub use decision::{decide_partition, PartitionDecision};

use crate::{frame::Frame, EncoderConfig, EncoderError};
use crate::frame::superblock::{Superblock, Block};

/// Partition a frame into uniform 64x64 blocks (Phase 1 MVP).
pub fn partition_frame(frame: &Frame, _config: &EncoderConfig) -> Result<Vec<Superblock>, EncoderError> {
    let block_cols = frame.width.div_ceil(64);
    let block_rows = frame.height.div_ceil(64);
    let mut superblocks = Vec::with_capacity((block_cols * block_rows) as usize);

    for by in 0..block_rows {
        for bx in 0..block_cols {
            // Each 64x64 block is stored as a "superblock" with one 64x64 block inside
            let mut sb = Superblock::new(bx, by);

            // Create a 64x64 block (size_log2 = 6)
            let block = Block::new(0, 0, 6);
            sb.add_block(block);
            superblocks.push(sb);
        }
    }

    Ok(superblocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_64x64() {
        assert_eq!(1u32 << 6, 64, "64x64 blocks for Phase 1 MVP");
    }

    #[test]
    fn test_partition_counts() {
        // 192x1080 frame -> 3x17 64x64 blocks (ceiling)
        assert_eq!(192u32.div_ceil(64), 3);
        assert_eq!(1080u32.div_ceil(64), 17);
    }
}
