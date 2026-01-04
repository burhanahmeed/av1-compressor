//! Adaptive quantization based on visual importance.

use crate::{EncoderConfig, Frame};

/// Parameters for adaptive quantization.
#[derive(Clone, Debug)]
pub struct AdaptiveQuantization {
    /// Base quantizer index.
    pub base_qindex: u8,

    /// Strength of adaptation (0.0 = uniform, 1.0 = full adaptation).
    pub strength: f32,

    /// Minimum Q index.
    pub min_qindex: u8,

    /// Maximum Q index.
    pub max_qindex: u8,
}

impl Default for AdaptiveQuantization {
    fn default() -> Self {
        Self {
            base_qindex: 100,
            strength: 0.5,
            min_qindex: 20,
            max_qindex: 200,
        }
    }
}

/// Calculate adaptive QP values for a frame.
///
/// Analyzes the frame to determine which regions need more or fewer bits
/// based on visual importance (edges, textures, smooth areas).
pub fn calculate_adaptive_qp(
    frame: &Frame,
    config: &EncoderConfig,
) -> Vec<u8> {
    let sb_cols = frame.width.div_ceil(128);
    let sb_rows = frame.height.div_ceil(128);
    let total_sbs = (sb_cols * sb_rows) as usize;

    let mut qp_map = vec![config.base_qindex; total_sbs];

    // At high speed presets, skip adaptive quantization
    if config.speed_preset > 6 {
        return qp_map;
    }

    // Calculate QP adjustment for each superblock
    for sb_y in 0..sb_rows {
        for sb_x in 0..sb_cols {
            let sb_idx = (sb_y * sb_cols + sb_x) as usize;

            // Calculate visual importance
            let importance = calculate_importance(sb_x, sb_y, frame);

            // Adjust Q based on importance
            // Higher importance = lower Q (more bits)
            // Lower importance = higher Q (fewer bits)
            let q_adjust = ((importance - 0.5) * -2.0 * config.base_qindex as f32 * 0.3) as i16;

            let new_q = (config.base_qindex as i16 + q_adjust)
                .clamp(0, 255) as u8;

            qp_map[sb_idx] = new_q;
        }
    }

    qp_map
}

/// Calculate visual importance of a superblock.
///
/// Returns a value from 0.0 (low importance) to 1.0 (high importance).
fn calculate_importance(sb_x: u32, sb_y: u32, frame: &Frame) -> f32 {
    let x = sb_x * 128;
    let y = sb_y * 128;

    // Clamp to frame bounds
    let x_end = (x + 128).min(frame.width);
    let y_end = (y + 128).min(frame.height);

    // Calculate edge density (Sobel-like)
    let edge_density = calculate_edge_density(x, y, x_end, y_end, frame);

    // Calculate texture complexity
    let texture = calculate_texture_complexity(x, y, x_end, y_end, frame);

    // Combine metrics
    // Edges and textures are important, so are dark/bright areas
    let importance = (edge_density * 0.6 + texture * 0.4).min(1.0);

    importance
}

/// Calculate edge density using a simple gradient approximation.
fn calculate_edge_density(
    x_start: u32,
    y_start: u32,
    x_end: u32,
    y_end: u32,
    frame: &Frame,
) -> f32 {
    let mut edge_count = 0usize;
    let mut total = 0usize;

    for y in y_start..y_end.saturating_sub(1) {
        for x in x_start..x_end.saturating_sub(1) {
            let center = frame.get_y(x, y) as i16;
            let right = frame.get_y(x + 1, y) as i16;
            let below = frame.get_y(x, y + 1) as i16;

            let h_diff = (right - center).abs();
            let v_diff = (below - center).abs();

            // Threshold for edge detection
            if h_diff > 20 || v_diff > 20 {
                edge_count += 1;
            }
            total += 1;
        }
    }

    if total == 0 {
        0.0
    } else {
        edge_count as f32 / total as f32
    }
}

/// Calculate texture complexity using variance.
fn calculate_texture_complexity(
    x_start: u32,
    y_start: u32,
    x_end: u32,
    y_end: u32,
    frame: &Frame,
) -> f32 {
    let mut sum: u64 = 0;
    let mut sum_sq: u64 = 0;
    let mut count = 0usize;

    for y in y_start..y_end {
        for x in x_start..x_end {
            let pixel = frame.get_y(x, y) as u64;
            sum += pixel;
            sum_sq += pixel * pixel;
            count += 1;
        }
    }

    if count == 0 {
        return 0.0;
    }

    let mean = sum as f64 / count as f64;
    let mean_sq = sum_sq as f64 / count as f64;
    let variance = mean_sq - mean * mean;

    // Normalize variance to 0-1 range
    (variance / 1000.0).min(1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adaptive_quantization_default() {
        let params = AdaptiveQuantization::default();
        assert_eq!(params.base_qindex, 100);
        assert_eq!(params.strength, 0.5);
    }

    #[test]
    fn test_importance_bounds() {
        // Test that importance is always in [0, 1]
        // (This is a conceptual test; actual implementation would need a frame)
    }
}
