//! Transform types and operations.

mod dct;
mod adst;
mod identity;
mod selector;

pub use dct::{forward_dct, inverse_dct};
pub use adst::{forward_adst, inverse_adst};
pub use identity::identity_transform;
pub use selector::{select_transform, TransformSize};

use crate::{EncoderConfig, EncoderError};
use crate::prediction::PredictedSuperblock;

/// Transform types used in AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransformType {
    /// DCT in both directions.
    DctDct,

    /// DCT horizontal, ADST vertical.
    DctAdst,

    /// ADST horizontal, DCT vertical.
    AdstDct,

    /// ADST in both directions.
    AdstAdst,

    /// Identity transform (no transform).
    Identity,

    /// DCT only horizontal.
    DctIdentity,

    /// Identity horizontal, ADST vertical.
    IdentityAdst,

    /// ADST horizontal, Identity vertical.
    AdstIdentity,

    /// Identity in both directions.
    IdentityIdentity,
}

impl TransformType {
    /// Get the default transform type.
    pub fn default() -> Self {
        TransformType::DctDct
    }

    /// Check if this transform has a horizontal component.
    pub fn has_horizontal(self) -> bool {
        !matches!(
            self,
            TransformType::IdentityIdentity | TransformType::IdentityAdst
        )
    }

    /// Check if this transform has a vertical component.
    pub fn has_vertical(self) -> bool {
        !matches!(
            self,
            TransformType::IdentityIdentity | TransformType::AdstIdentity
        )
    }

    /// Get the horizontal transform type.
    pub fn horizontal_type(self) -> TxType {
        match self {
            TransformType::DctDct | TransformType::DctAdst => TxType::DCT,
            TransformType::AdstDct | TransformType::AdstAdst => TxType::ADST,
            TransformType::Identity
            | TransformType::DctIdentity
            | TransformType::IdentityIdentity => TxType::Identity,
            TransformType::IdentityAdst => TxType::Identity,
            TransformType::AdstIdentity => TxType::ADST,
        }
    }

    /// Get the vertical transform type.
    pub fn vertical_type(self) -> TxType {
        match self {
            TransformType::DctDct | TransformType::AdstDct => TxType::DCT,
            TransformType::DctAdst | TransformType::AdstAdst => TxType::ADST,
            TransformType::Identity
            | TransformType::DctIdentity
            | TransformType::IdentityIdentity => TxType::Identity,
            TransformType::IdentityAdst => TxType::Identity,
            TransformType::AdstIdentity => TxType::ADST,
        }
    }
}

/// Individual transform type (horizontal or vertical).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TxType {
    DCT,
    ADST,
    Identity,
}

/// Transform an entire frame of predicted superblocks.
pub fn transform_frame(
    predicted: &[PredictedSuperblock],
    _config: &EncoderConfig,
) -> Result<Vec<TransformedSuperblock>, EncoderError> {
    let mut results = Vec::with_capacity(predicted.len());

    for psb in predicted {
        let mut transformed_blocks = Vec::with_capacity(psb.blocks.len());

        for block in &psb.blocks {
            // Calculate residual and transform
            let residual = vec![0i16; 64]; // Placeholder
            let coeffs = forward_transform_block(&residual, 8, TransformType::DctDct);
            transformed_blocks.push(TransformedBlock {
                block_index: block.block_index,
                coefficients: coeffs,
            });
        }

        results.push(TransformedSuperblock {
            sb_index: psb.sb_index,
            blocks: transformed_blocks,
        });
    }

    Ok(results)
}

/// Apply forward transform to a residual block.
///
/// # Parameters
/// - `residual`: Residual data
/// - `size`: Block size (must be power of 2)
/// - `tx_type`: Transform type to apply
///
/// # Returns
/// Transform coefficients.
pub fn forward_transform_block(
    residual: &[i16],
    size: u32,
    tx_type: TransformType,
) -> Vec<i32> {
    // Ensure size is power of 2
    assert!(size.is_power_of_two(), "Transform size must be power of 2");
    assert!(residual.len() == (size * size) as usize);

    match tx_type {
        TransformType::DctDct => forward_dct(residual, size),
        TransformType::AdstAdst => forward_adst(residual, size),
        TransformType::Identity | TransformType::IdentityIdentity => {
            identity_transform(residual, size).iter().map(|&c| c as i32).collect()
        }
        _ => {
            // For hybrid transforms, apply appropriate transforms
            // For now, default to DCT
            forward_dct(residual, size)
        }
    }
}

/// Apply inverse transform to coefficients (for reconstruction).
///
/// # Parameters
/// - `coefficients`: Transform coefficients
/// - `size`: Block size
/// - `tx_type`: Transform type
///
/// # Returns
/// Reconstructed residual.
pub fn inverse_transform_block(
    coefficients: &[i32],
    size: u32,
    tx_type: TransformType,
) -> Vec<i16> {
    match tx_type {
        TransformType::DctDct => inverse_dct(coefficients, size),
        TransformType::AdstAdst => inverse_adst(coefficients, size),
        TransformType::Identity | TransformType::IdentityIdentity => {
            coefficients.iter().map(|&c| c as i16).collect()
        }
        _ => {
            // Default to DCT for hybrid transforms
            inverse_dct(coefficients, size)
        }
    }
}

/// Result of transforming a superblock.
pub struct TransformedSuperblock {
    /// Superblock coordinates.
    pub sb_index: (u32, u32),

    /// Transformed blocks.
    pub blocks: Vec<TransformedBlock>,
}

/// Result of transforming a block.
pub struct TransformedBlock {
    /// Block coordinates within superblock.
    pub block_index: (u8, u8),

    /// Transform coefficients.
    pub coefficients: Vec<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transform_type_defaults() {
        assert_eq!(TransformType::default(), TransformType::DctDct);
    }

    #[test]
    fn test_transform_type_components() {
        assert!(TransformType::DctDct.has_horizontal());
        assert!(TransformType::DctDct.has_vertical());
        assert!(!TransformType::IdentityIdentity.has_horizontal());
        assert!(!TransformType::IdentityIdentity.has_vertical());
    }

    #[test]
    fn test_transform_type_split() {
        assert_eq!(TransformType::DctAdst.horizontal_type(), TxType::DCT);
        assert_eq!(TransformType::DctAdst.vertical_type(), TxType::ADST);
        assert_eq!(TransformType::AdstDct.horizontal_type(), TxType::ADST);
        assert_eq!(TransformType::AdstDct.vertical_type(), TxType::DCT);
    }
}
