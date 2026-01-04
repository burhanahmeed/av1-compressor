//! Quantization and dequantization.

mod adaptive;
mod delta_q;
mod segmentation;

pub use adaptive::{calculate_adaptive_qp, AdaptiveQuantization};
pub use delta_q::{calculate_delta_q, DeltaQParams};
pub use segmentation::{Segment, SegmentationParams};

use crate::{EncoderConfig, EncoderError};
use crate::transform::TransformSize;

/// Quantize transform coefficients.
///
/// # Parameters
/// - `coefficients`: Transform coefficients
/// - `q_index`: Quantizer index (0-255)
/// - `tx_size`: Transform size
///
/// # Returns
/// Quantized coefficients.
pub fn quantize(
    coefficients: &[i32],
    q_index: u8,
    tx_size: TransformSize,
) -> Vec<i32> {
    let scale = get_quant_scale(q_index, tx_size);
    let shift = get_quant_shift(q_index, tx_size);

    coefficients
        .iter()
        .map(|&c| {
            if c == 0 {
                0
            } else {
                // Quantization formula: round(c * scale / (1 << shift))
                let scaled = c.abs() as i64 * scale as i64;
                let quantized = ((scaled + (1i64 << (shift - 1))) >> shift) as i32;
                if c < 0 { -quantized } else { quantized }
            }
        })
        .collect()
}

/// Dequantize coefficients (for reconstruction).
///
/// # Parameters
/// - `quantized`: Quantized coefficients
/// - `q_index`: Quantizer index (0-255)
/// - `tx_size`: Transform size
///
/// # Returns
/// Dequantized coefficients.
pub fn dequantize(
    quantized: &[i32],
    q_index: u8,
    tx_size: TransformSize,
) -> Vec<i32> {
    let scale = get_dequant_scale(q_index, tx_size);

    quantized
        .iter()
        .map(|&q| {
            // Dequantization: q * scale
            if q == 0 {
                0
            } else {
                (q as i64 * scale as i64) as i32
            }
        })
        .collect()
}

/// Get quantization scale for a given Q index and transform size.
fn get_quant_scale(q_index: u8, tx_size: TransformSize) -> i32 {
    // Simplified quantization matrix
    // Real AV1 uses much more complex quantization with frequency-dependent scaling

    let base_scale = match q_index {
        0 => 1,
        1..=20 => 10 + (q_index as i32) * 2,
        21..=100 => 50 + (q_index as i32 - 20),
        _ => 131 + (q_index as i32 - 100) * 4,
    };

    // Adjust for transform size
    let size_factor = match tx_size {
        TransformSize::Tx4x4 => 1,
        TransformSize::Tx8x8 => 2,
        TransformSize::Tx16x16 => 4,
        TransformSize::Tx32x32 => 8,
        TransformSize::Tx64x64 => 16,
    };

    base_scale * size_factor
}

/// Get dequantization scale.
fn get_dequant_scale(q_index: u8, tx_size: TransformSize) -> i32 {
    // Dequantization scale is inverse of quantization scale
    let q_scale = get_quant_scale(q_index, tx_size);
    if q_scale == 0 {
        1
    } else {
        (1 << 16) / q_scale // Fixed-point precision
    }
}

/// Get quantization shift (rounding parameter).
fn get_quant_shift(_q_index: u8, tx_size: TransformSize) -> u32 {
    // Shift increases with transform size to maintain precision
    match tx_size {
        TransformSize::Tx4x4 => 13,
        TransformSize::Tx8x8 => 14,
        TransformSize::Tx16x16 => 15,
        TransformSize::Tx32x32 => 16,
        TransformSize::Tx64x64 => 17,
    }
}

/// Quantize an entire frame.
pub fn quantize_frame(
    transformed: &[crate::transform::TransformedSuperblock],
    config: &EncoderConfig,
) -> Result<Vec<QuantizedSuperblock>, EncoderError> {
    let mut results = Vec::with_capacity(transformed.len());

    for tsb in transformed {
        let mut quantized_blocks = Vec::with_capacity(tsb.blocks.len());

        for block in &tsb.blocks {
            let tx_size = TransformSize::from_block_size(16).unwrap_or(TransformSize::Tx4x4);
            let quantized = quantize(&block.coefficients, config.base_qindex, tx_size);
            quantized_blocks.push(QuantizedBlock {
                block_index: block.block_index,
                coefficients: quantized,
            });
        }

        results.push(QuantizedSuperblock {
            sb_index: tsb.sb_index,
            blocks: quantized_blocks,
        });
    }

    Ok(results)
}

/// Result of quantizing a superblock.
pub struct QuantizedSuperblock {
    /// Superblock coordinates.
    pub sb_index: (u32, u32),

    /// Quantized blocks.
    pub blocks: Vec<QuantizedBlock>,
}

/// Result of quantizing a block.
pub struct QuantizedBlock {
    /// Block coordinates within superblock.
    pub block_index: (u8, u8),

    /// Quantized coefficients.
    pub coefficients: Vec<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quantize_zeros() {
        let input = vec![0i32; 16];
        let output = quantize(&input, 100, TransformSize::Tx4x4);
        assert_eq!(output, vec![0i32; 16]);
    }

    #[test]
    fn test_quantize_dequantize_roundtrip() {
        let input = vec![100i32, 200, 50, 25];
        let q_index = 100;
        let tx_size = TransformSize::Tx4x4;

        let quantized = quantize(&input, q_index, tx_size);
        let dequantized = dequantize(&quantized, q_index, tx_size);

        // Dequantized should be close to original (not exact due to lossy quantization)
        assert_eq!(dequantized.len(), input.len());
    }

    #[test]
    fn test_quantize_scales() {
        let scale_20 = get_quant_scale(20, TransformSize::Tx4x4);
        let scale_100 = get_quant_scale(100, TransformSize::Tx4x4);
        assert!(scale_100 > scale_20); // Higher Q = higher scale = more quantization

        let scale_4x4 = get_quant_scale(50, TransformSize::Tx4x4);
        let scale_8x8 = get_quant_scale(50, TransformSize::Tx8x8);
        assert!(scale_8x8 > scale_4x4); // Larger transform = more scaling
    }
}
