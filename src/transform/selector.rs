//! Transform type and size selection logic.

use super::TransformType;
use crate::{EncoderConfig, EncoderError};

/// Transform sizes supported in AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransformSize {
    Tx4x4,
    Tx8x8,
    Tx16x16,
    Tx32x32,
    Tx64x64,
}

impl TransformSize {
    /// Get the width/height of this transform size (square).
    pub fn size(self) -> u32 {
        match self {
            TransformSize::Tx4x4 => 4,
            TransformSize::Tx8x8 => 8,
            TransformSize::Tx16x16 => 16,
            TransformSize::Tx32x32 => 32,
            TransformSize::Tx64x64 => 64,
        }
    }

    /// Get log2 of the size.
    pub fn size_log2(self) -> u8 {
        match self {
            TransformSize::Tx4x4 => 2,
            TransformSize::Tx8x8 => 3,
            TransformSize::Tx16x16 => 4,
            TransformSize::Tx32x32 => 5,
            TransformSize::Tx64x64 => 6,
        }
    }

    /// Get the number of coefficients.
    pub fn coefficient_count(self) -> usize {
        let s = self.size();
        (s * s) as usize
    }

    /// Convert from a block size to transform size.
    pub fn from_block_size(block_size: u32) -> Option<Self> {
        match block_size {
            4 => Some(TransformSize::Tx4x4),
            8 => Some(TransformSize::Tx8x8),
            16 => Some(TransformSize::Tx16x16),
            32 => Some(TransformSize::Tx32x32),
            64 => Some(TransformSize::Tx64x64),
            _ => None,
        }
    }

    /// Check if this transform size can be used with the given block size.
    pub fn fits_in_block(self, block_size: u32) -> bool {
        self.size() <= block_size
    }

    /// Iterate over all transform sizes.
    pub fn all() -> &'static [TransformSize] {
        &[
            TransformSize::Tx4x4,
            TransformSize::Tx8x8,
            TransformSize::Tx16x16,
            TransformSize::Tx32x32,
            TransformSize::Tx64x64,
        ]
    }
}

/// Select the best transform type for a block.
///
/// Uses rate-distortion optimization to choose between:
/// - DCT (good for smooth content)
/// - ADST (good for directional content)
/// - Identity (good for sparse/already-transformed data)
pub fn select_transform(
    residual: &[i16],
    block_x: u32,
    block_y: u32,
    config: &EncoderConfig,
) -> TransformType {
    // At high speed presets, just use DCT
    if config.speed_preset > 6 {
        return TransformType::DctDct;
    }

    // Calculate residual energy
    let energy = calculate_energy(residual);

    // Check if residual is sparse (mostly zeros)
    let non_zero_count = residual.iter().filter(|&&c| c != 0).count();
    let sparsity = 1.0 - (non_zero_count as f64 / residual.len() as f64);

    // If very sparse, use identity transform
    if sparsity > 0.9 && energy < 100.0 {
        return TransformType::IdentityIdentity;
    }

    // Calculate horizontal and vertical gradients
    let h_grad = calculate_horizontal_gradient(residual, block_x);
    let v_grad = calculate_vertical_gradient(residual, block_y);

    // Choose transform based on gradient direction
    match (h_grad, v_grad) {
        (h, v) if h > v * 2.0 => TransformType::AdstDct,   // Strong horizontal edges
        (h, v) if v > h * 2.0 => TransformType::DctAdst,   // Strong vertical edges
        (h, v) if h > 50.0 || v > 50.0 => TransformType::AdstAdst, // Directional content
        _ => TransformType::DctDct,                          // Default to DCT
    }
}

/// Select transform size based on block size and content.
pub fn select_transform_size(
    block_size: u32,
    residual: &[i16],
    config: &EncoderConfig,
) -> TransformSize {
    // Default: transform size equals block size
    let default_size = TransformSize::from_block_size(block_size);

    // At high speed, use default
    if config.speed_preset > 6 {
        return default_size.unwrap_or(TransformSize::Tx4x4);
    }

    // For larger blocks, consider splitting the transform
    // This can improve compression for complex content
    match block_size {
        64 => {
            // Check if we should use 32x32 transforms
            let variance_64 = calculate_variance(residual, 64);
            if variance_64 < 500.0 {
                // Low variance - use larger transform
                TransformSize::Tx64x64
            } else {
                // High variance - use smaller transforms
                TransformSize::Tx32x32
            }
        }
        32 => {
            let variance_32 = calculate_variance(residual, 32);
            if variance_32 < 1000.0 {
                TransformSize::Tx32x32
            } else {
                TransformSize::Tx16x16
            }
        }
        _ => {
            // For smaller blocks, use block size
            default_size.unwrap_or(TransformSize::Tx4x4)
        }
    }
}

/// Calculate the energy (sum of squares) of the residual.
fn calculate_energy(residual: &[i16]) -> f64 {
    residual.iter().map(|&c| (c as f64).powi(2)).sum()
}

/// Calculate the variance of the residual.
fn calculate_variance(residual: &[i16], size: u32) -> f64 {
    if residual.is_empty() {
        return 0.0;
    }

    let mean = residual.iter().map(|&c| c as f64).sum::<f64>() / residual.len() as f64;
    let variance = residual.iter().map(|&c| (c as f64 - mean).powi(2)).sum::<f64>() / residual.len() as f64;

    variance
}

/// Calculate horizontal gradient (indicates vertical edges).
fn calculate_horizontal_gradient(residual: &[i16], _block_x: u32) -> f64 {
    if residual.len() < 2 {
        return 0.0;
    }

    // Calculate average horizontal difference
    let mut sum = 0.0f64;
    let mut count = 0usize;

    // Sample horizontal differences
    for i in 0..residual.len().saturating_sub(1) {
        if (i + 1) % 4 != 0 {
            // Don't wrap around rows
            let diff = (residual[i + 1] - residual[i]).abs() as f64;
            sum += diff;
            count += 1;
        }
    }

    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

/// Calculate vertical gradient (indicates horizontal edges).
fn calculate_vertical_gradient(residual: &[i16], _block_y: u32) -> f64 {
    if residual.len() < 4 {
        return 0.0;
    }

    let size = (residual.len() as f64).sqrt() as usize;
    if size < 2 {
        return 0.0;
    }

    // Calculate average vertical difference
    let mut sum = 0.0f64;
    let mut count = 0usize;

    for y in 0..size - 1 {
        for x in 0..size {
            let idx = y * size + x;
            let below = (y + 1) * size + x;
            if below < residual.len() {
                let diff = (residual[below] - residual[idx]).abs() as f64;
                sum += diff;
                count += 1;
            }
        }
    }

    if count == 0 {
        0.0
    } else {
        sum / count as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transform_size_properties() {
        assert_eq!(TransformSize::Tx4x4.size(), 4);
        assert_eq!(TransformSize::Tx16x16.size_log2(), 4);
        assert_eq!(TransformSize::Tx8x8.coefficient_count(), 64);
    }

    #[test]
    fn test_transform_size_from_block() {
        assert_eq!(TransformSize::from_block_size(4), Some(TransformSize::Tx4x4));
        assert_eq!(TransformSize::from_block_size(32), Some(TransformSize::Tx32x32));
        assert_eq!(TransformSize::from_block_size(128), None);
    }

    #[test]
    fn test_transform_size_fits() {
        assert!(TransformSize::Tx4x4.fits_in_block(8));
        assert!(TransformSize::Tx8x8.fits_in_block(8));
        assert!(!TransformSize::Tx16x16.fits_in_block(8));
    }

    #[test]
    fn test_calculate_energy() {
        let zeros = vec![0i16; 16];
        assert_eq!(calculate_energy(&zeros), 0.0);

        let ones = vec![1i16; 16];
        assert!((calculate_energy(&ones) - 16.0).abs() < 0.01);
    }
}
