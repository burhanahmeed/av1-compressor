//! Frame partitioning into superblocks and blocks.

mod patterns;
mod decision;

pub use patterns::{Partition, PartitionType};
pub use decision::{decide_partition, PartitionDecision};

use crate::{frame::Frame, EncoderConfig, EncoderError};
use crate::frame::superblock::Superblock;

/// Partition a frame into superblocks.
pub fn partition_frame(frame: &Frame, config: &EncoderConfig) -> Result<Vec<Superblock>, EncoderError> {
    let sb_cols = frame.width.div_ceil(128);
    let sb_rows = frame.height.div_ceil(128);
    let mut superblocks = Vec::with_capacity((sb_cols * sb_rows) as usize);

    for sb_y in 0..sb_rows {
        for sb_x in 0..sb_cols {
            let mut sb = Superblock::new(sb_x, sb_y);

            // Partition this superblock recursively
            partition_superblock(&mut sb, frame, config, 0, 0, 7);

            superblocks.push(sb);
        }
    }

    Ok(superblocks)
}

/// Recursively partition a region into blocks.
///
/// # Parameters
/// - `sb`: Superblock being partitioned
/// - `frame`: Input frame
/// - `config`: Encoder configuration
/// - `x`: X offset within superblock (pixels)
/// - `y`: Y offset within superblock (pixels)
/// - `size_log2`: Log2 of the region size (7=128x128, ..., 2=4x4)
fn partition_superblock(
    sb: &mut Superblock,
    frame: &Frame,
    config: &EncoderConfig,
    x: u32,
    y: u32,
    size_log2: u8,
) {
    // Stop at minimum block size (4x4)
    if size_log2 <= 2 {
        let block = crate::frame::superblock::Block::new(x as u8, y as u8, size_log2);
        sb.add_block(block);
        return;
    }

    // Decide how to partition this region
    let partition = decide_partition(x, y, size_log2, frame, config);

    let size = 1u32 << size_log2;
    let half = size >> 1;
    let new_size_log2 = size_log2 - 1;

    match partition {
        Partition::None => {
            // Don't split - create a block at this size
            let block = crate::frame::superblock::Block::new(x as u8, y as u8, size_log2);
            sb.add_block(block);
        }
        Partition::Horizontal => {
            // Split horizontally
            partition_superblock(sb, frame, config, x, y, new_size_log2);
            partition_superblock(sb, frame, config, x, y + half, new_size_log2);
        }
        Partition::Vertical => {
            // Split vertically
            partition_superblock(sb, frame, config, x, y, new_size_log2);
            partition_superblock(sb, frame, config, x + half, y, new_size_log2);
        }
        Partition::Quad => {
            // 4-way split
            partition_superblock(sb, frame, config, x, y, new_size_log2);
            partition_superblock(sb, frame, config, x + half, y, new_size_log2);
            partition_superblock(sb, frame, config, x, y + half, new_size_log2);
            partition_superblock(sb, frame, config, x + half, y + half, new_size_log2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_sizes() {
        assert_eq!(1u32 << 7, 128);
        assert_eq!(1u32 << 6, 64);
        assert_eq!(1u32 << 5, 32);
        assert_eq!(1u32 << 4, 16);
        assert_eq!(1u32 << 3, 8);
        assert_eq!(1u32 << 2, 4);
    }
}
