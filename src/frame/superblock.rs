//! Superblock and block structures.

use crate::{
    frame::Diff,
    partition::Partition,
    prediction::{MotionVector, PredictionMode},
    transform::TransformType,
};

/// AV1 superblock (64x64 pixels for MVP).
#[derive(Debug)]
pub struct Superblock {
    /// Superblock X coordinate (in superblock units).
    pub x: u32,

    /// Superblock Y coordinate (in superblock units).
    pub y: u32,

    /// Partition tree for this superblock.
    pub partitions: Vec<PartitionNode>,

    /// Leaf blocks (actual encoded blocks).
    pub blocks: Vec<Block>,

    /// Quantization delta for this superblock.
    pub delta_q: i8,

    /// Loop restoration filter level.
    pub restoration_level: u8,
}

impl Superblock {
    /// Create a new superblock at the given coordinates.
    pub fn new(x: u32, y: u32) -> Self {
        Self {
            x,
            y,
            partitions: Vec::new(),
            blocks: Vec::new(),
            delta_q: 0,
            restoration_level: 0,
        }
    }

    /// Get the pixel coordinates of this superblock's origin.
    /// Superblocks are 64x64 pixels for this MVP implementation.
    pub fn origin(&self) -> (u32, u32) {
        (self.x * 64, self.y * 64)
    }

    /// Add a block to this superblock.
    pub fn add_block(&mut self, block: Block) {
        self.blocks.push(block);
    }
}

/// A node in the partition tree.
#[derive(Debug)]
pub enum PartitionNode {
    /// Leaf node - contains a block.
    Leaf(Block),

    /// Internal node - contains child partitions.
    Internal {
        /// Partition pattern used.
        partition: Partition,

        /// Child partition nodes.
        children: Vec<PartitionNode>,
    },
}

/// A block within a superblock partition.
#[derive(Debug)]
pub struct Block {
    /// Block X offset within superblock (pixels).
    pub x: u8,

    /// Block Y offset within superblock (pixels).
    pub y: u8,

    /// Block size (log2: 7=128x128, 6=64x64, ..., 2=4x4).
    pub size_log2: u8,

    /// Prediction mode.
    pub prediction: PredictionMode,

    /// Motion vector (for inter blocks).
    pub motion_vector: Option<MotionVector>,

    /// Transform type.
    pub transform: TransformType,

    /// Quantized transform coefficients.
    pub coefficients: Vec<i32>,

    /// Skip flag (no coefficients to code).
    pub skip: bool,

    /// Lossless flag.
    pub lossless: bool,
}

impl Block {
    /// Create a new block.
    pub fn new(x: u8, y: u8, size_log2: u8) -> Self {
        Self {
            x,
            y,
            size_log2,
            prediction: PredictionMode::default(),
            motion_vector: None,
            transform: TransformType::DctDct,
            coefficients: Vec::new(),
            skip: false,
            lossless: false,
        }
    }

    /// Get the block size in pixels.
    pub fn size(&self) -> u32 {
        1u32 << self.size_log2
    }

    /// Get the block width in pixels.
    pub fn width(&self) -> u32 {
        1u32 << self.size_log2
    }

    /// Get the block height in pixels.
    pub fn height(&self) -> u32 {
        1u32 << self.size_log2
    }

    /// Get the number of pixels in this block.
    pub fn pixel_count(&self) -> usize {
        let size = self.size();
        (size * size) as usize
    }

    /// Calculate the number of coefficients based on transform size.
    pub fn coefficient_count(&self) -> usize {
        self.pixel_count()
    }

    /// Check if this block uses intra prediction.
    pub fn is_intra(&self) -> bool {
        self.prediction.is_intra()
    }

    /// Check if this block uses inter prediction.
    pub fn is_inter(&self) -> bool {
        self.prediction.is_inter()
    }

    /// Check if this block has any coefficients.
    pub fn has_coefficients(&self) -> bool {
        !self.coefficients.is_empty() && !self.skip
    }
}

/// Block size enumeration.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockSize {
    B4x4,
    B4x8,
    B8x4,
    B8x8,
    B8x16,
    B16x8,
    B16x16,
    B16x32,
    B32x16,
    B32x32,
    B32x64,
    B64x32,
    B64x64,
    B64x128,
    B128x64,
    B128x128,
}

impl BlockSize {
    /// Get the width of this block size.
    pub fn width(self) -> u32 {
        match self {
            BlockSize::B4x4 | BlockSize::B4x8 => 4,
            BlockSize::B8x4 | BlockSize::B8x8 | BlockSize::B8x16 => 8,
            BlockSize::B16x8 | BlockSize::B16x16 | BlockSize::B16x32 => 16,
            BlockSize::B32x16 | BlockSize::B32x32 | BlockSize::B32x64 => 32,
            BlockSize::B64x32 | BlockSize::B64x64 | BlockSize::B64x128 => 64,
            BlockSize::B128x64 | BlockSize::B128x128 => 128,
        }
    }

    /// Get the height of this block size.
    pub fn height(self) -> u32 {
        match self {
            BlockSize::B4x4 | BlockSize::B8x4 => 4,
            BlockSize::B4x8 | BlockSize::B8x8 | BlockSize::B16x8 => 8,
            BlockSize::B8x16 | BlockSize::B16x16 | BlockSize::B32x16 => 16,
            BlockSize::B16x32 | BlockSize::B32x32 | BlockSize::B64x32 => 32,
            BlockSize::B32x64 | BlockSize::B64x64 | BlockSize::B128x64 => 64,
            BlockSize::B64x128 | BlockSize::B128x128 => 128,
        }
    }

    /// Check if this is a square block.
    pub fn is_square(self) -> bool {
        self.width() == self.height()
    }

    /// Get the log2 of the width.
    pub fn width_log2(self) -> u8 {
        self.width().trailing_zeros() as u8
    }

    /// Get the log2 of the height.
    pub fn height_log2(self) -> u8 {
        self.height().trailing_zeros() as u8
    }

    /// Get the area (number of pixels).
    pub fn area(self) -> u32 {
        self.width() * self.height()
    }

    /// Check if this is a valid block size for the given superblock size.
    pub fn fits_in_sb128(self) -> bool {
        self.width() <= 128 && self.height() <= 128
    }
}
