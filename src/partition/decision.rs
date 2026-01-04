//! Partition decision logic using rate-distortion optimization.

use crate::{EncoderConfig, Frame};
use super::Partition;

/// Decide how to partition a region.
///
/// This is a simplified placeholder. A real implementation would use:
/// - Rate-distortion optimization (RDO)
/// - Content analysis (variance, edge detection)
/// - Lookahead at prediction residuals
pub fn decide_partition(
    x: u32,
    y: u32,
    size_log2: u8,
    frame: &Frame,
    config: &EncoderConfig,
) -> Partition {
    let size = 1u32 << size_log2;

    // At speed presets > 6, use simpler partitioning
    if config.speed_preset > 6 {
        return simple_partition(x, y, size_log2, frame, config);
    }

    // Calculate content complexity
    let complexity = calculate_complexity(x, y, size, frame);

    // Higher complexity -> more splitting
    // Lower complexity -> larger blocks
    let threshold = match size_log2 {
        7 => 1000.0,  // 128x128: split if very complex
        6 => 500.0,   // 64x64
        5 => 250.0,   // 32x32
        4 => 100.0,   // 16x16
        _ => 0.0,
    };

    if complexity > threshold && size_log2 > 3 {
        // Split further
        Partition::Quad
    } else {
        // Don't split
        Partition::None
    }
}

/// Simple partitioning for fast encoding.
fn simple_partition(
    _x: u32,
    _y: u32,
    size_log2: u8,
    _frame: &Frame,
    _config: &EncoderConfig,
) -> Partition {
    // At high speed, just use uniform 64x64 blocks
    if size_log2 >= 6 {
        Partition::Quad
    } else {
        Partition::None
    }
}

/// Calculate content complexity of a region.
///
/// Uses variance as a simple complexity metric.
fn calculate_complexity(x: u32, y: u32, size: u32, frame: &Frame) -> f64 {
    // Calculate variance of the luma channel
    let mut sum: u64 = 0;
    let mut sum_sq: u64 = 0;
    let mut count = 0u64;

    // Clamp to frame bounds
    let y_end = (y + size).min(frame.height);
    let x_end = (x + size).min(frame.width);

    for py in y..y_end {
        for px in x..x_end {
            let pixel = frame.get_y(px, py) as u64;
            sum += pixel;
            sum_sq += (pixel * pixel) as u64;
            count += 1;
        }
    }

    if count == 0 {
        return 0.0;
    }

    let mean = sum as f64 / count as f64;
    let mean_sq = sum_sq as f64 / count as f64;
    let variance = mean_sq - (mean * mean);

    variance
}

/// Partition decision result with RDO metrics.
#[derive(Debug)]
pub struct PartitionDecision {
    /// The chosen partition.
    pub partition: Partition,

    /// Estimated rate (bits).
    pub rate: f64,

    /// Estimated distortion.
    pub distortion: f64,

    /// Rate-distortion cost.
    pub rd_cost: f64,
}

impl PartitionDecision {
    /// Create a new partition decision.
    pub fn new(partition: Partition, rate: f64, distortion: f64, lambda: f64) -> Self {
        let rd_cost = rate + lambda * distortion;
        Self {
            partition,
            rate,
            distortion,
            rd_cost,
        }
    }

    /// Check if this decision is better than another (lower RD cost).
    pub fn is_better_than(&self, other: &Self) -> bool {
        self.rd_cost < other.rd_cost
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_child_count() {
        assert_eq!(Partition::None.child_count(), 1);
        assert_eq!(Partition::Horizontal.child_count(), 2);
        assert_eq!(Partition::Vertical.child_count(), 2);
        assert_eq!(Partition::Quad.child_count(), 4);
    }

    #[test]
    fn test_partition_decision_comparison() {
        let decision1 = PartitionDecision::new(Partition::Quad, 100.0, 50.0, 1.0);
        let decision2 = PartitionDecision::new(Partition::None, 80.0, 60.0, 1.0);

        // decision1: 100 + 1*50 = 150
        // decision2: 80 + 1*60 = 140
        assert!(decision2.is_better_than(&decision1));
        assert!(!decision1.is_better_than(&decision2));
    }
}
