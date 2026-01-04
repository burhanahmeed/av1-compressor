//! Partition patterns for recursive block splitting.

/// Partition type for splitting a block region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Partition {
    /// No partition - keep as a single block.
    None,

    /// Horizontal split (two blocks stacked vertically).
    Horizontal,

    /// Vertical split (two blocks side by side).
    Vertical,

    /// Quad split (four blocks in a 2x2 grid).
    Quad,
}

impl Partition {
    /// Check if this partition splits the block.
    pub fn splits(self) -> bool {
        !matches!(self, Partition::None)
    }

    /// Get the number of child partitions.
    pub fn child_count(self) -> usize {
        match self {
            Partition::None => 1,
            Partition::Horizontal | Partition::Vertical => 2,
            Partition::Quad => 4,
        }
    }
}

/// Partition type context (based on block size and neighbors).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionContext {
    /// Square block.
    Square,

    /// Horizontal rectangle (wider than tall).
    HorizontalRect,

    /// Vertical rectangle (taller than wide).
    VerticalRect,
}

impl PartitionContext {
    /// Get the partition context for a given block size.
    pub fn from_size(width: u32, height: u32) -> Self {
        if width == height {
            PartitionContext::Square
        } else if width > height {
            PartitionContext::HorizontalRect
        } else {
            PartitionContext::VerticalRect
        }
    }

    /// Get valid partition types for this context.
    pub fn valid_partitions(self) -> &'static [Partition] {
        match self {
            PartitionContext::Square => &[
                Partition::None,
                Partition::Horizontal,
                Partition::Vertical,
                Partition::Quad,
            ],
            PartitionContext::HorizontalRect => &[
                Partition::None,
                Partition::Horizontal,
            ],
            PartitionContext::VerticalRect => &[
                Partition::None,
                Partition::Vertical,
            ],
        }
    }
}

/// Partition type for AV1 (extended with more options).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionType {
    /// PARTITION_NONE
    None,

    /// PARTITION_HORZ
    Horizontal,

    /// PARTITION_VERT
    Vertical,

    /// PARTITION_SPLIT
    Quad,

    /// PARTITION_HORZ_A (3-way horizontal split, top is split)
    HorzA,

    /// PARTITION_HORZ_B (3-way horizontal split, bottom is split)
    HorzB,

    /// PARTITION_VERT_A (3-way vertical split, left is split)
    VertA,

    /// PARTITION_VERT_B (3-way vertical split, right is split)
    VertB,

    /// PARTITION_HORZ_4 (4-way horizontal split)
    Horz4,

    /// PARTITION_VERT_4 (4-way vertical split)
    Vert4,
}

impl From<PartitionType> for Partition {
    fn from(pt: PartitionType) -> Self {
        match pt {
            PartitionType::None => Partition::None,
            PartitionType::Horizontal => Partition::Horizontal,
            PartitionType::Vertical => Partition::Vertical,
            PartitionType::Quad => Partition::Quad,
            _ => Partition::Quad, // Default complex partitions to quad
        }
    }
}
