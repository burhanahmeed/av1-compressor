//! Frame prediction (intra and inter).

pub mod intra;
mod inter;
pub mod motion;

pub use intra::{IntraMode, predict_intra};
pub use inter::{InterMode, predict_inter};
pub use motion::{MotionEstimation, MotionVector, ReferenceFrame};

use crate::{EncoderConfig, EncoderError, Frame};
use crate::frame::superblock::Superblock;

/// All prediction modes in AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PredictionMode {
    // Intra modes
    DC,
    V,
    H,
    Smooth,
    SmoothV,
    SmoothH,
    Paeth,
    Directional(u8), // 0-63 = angular directions
    ChromaFromLuma,

    // Inter modes
    NearestMv,
    NearMv,
    ZeroMv,
    NewMv,
    Compound,
    CompoundWarped,
}

impl PredictionMode {
    /// Create a default prediction mode.
    pub fn default() -> Self {
        PredictionMode::DC
    }

    /// Check if this is an intra prediction mode.
    pub fn is_intra(self) -> bool {
        matches!(
            self,
            PredictionMode::DC
                | PredictionMode::V
                | PredictionMode::H
                | PredictionMode::Smooth
                | PredictionMode::SmoothV
                | PredictionMode::SmoothH
                | PredictionMode::Paeth
                | PredictionMode::Directional(_)
                | PredictionMode::ChromaFromLuma
        )
    }

    /// Check if this is an inter prediction mode.
    pub fn is_inter(self) -> bool {
        !self.is_intra()
    }

    /// Get the intra mode if this is an intra prediction.
    pub fn as_intra(self) -> Option<IntraMode> {
        match self {
            PredictionMode::DC => Some(IntraMode::DC),
            PredictionMode::V => Some(IntraMode::V),
            PredictionMode::H => Some(IntraMode::H),
            PredictionMode::Smooth => Some(IntraMode::Smooth),
            PredictionMode::SmoothV => Some(IntraMode::SmoothV),
            PredictionMode::SmoothH => Some(IntraMode::SmoothH),
            PredictionMode::Paeth => Some(IntraMode::Paeth),
            PredictionMode::Directional(angle) => Some(IntraMode::Directional(angle)),
            PredictionMode::ChromaFromLuma => Some(IntraMode::ChromaFromLuma),
            _ => None,
        }
    }
}

/// Predict an entire frame (partitioned into superblocks).
pub fn predict_frame(
    superblocks: &[Superblock],
    frame: &Frame,
    state: &crate::encoder::state::EncoderState,
) -> Result<Vec<PredictedSuperblock>, EncoderError> {
    let mut results = Vec::with_capacity(superblocks.len());

    for sb in superblocks {
        let predicted = predict_superblock(sb, frame, state)?;
        results.push(predicted);
    }

    Ok(results)
}

/// Predict a single superblock.
fn predict_superblock(
    sb: &Superblock,
    frame: &Frame,
    state: &crate::encoder::state::EncoderState,
) -> Result<PredictedSuperblock, EncoderError> {
    let mut predicted_blocks = Vec::with_capacity(sb.blocks.len());

    for block in &sb.blocks {
        let predicted = predict_block(block, sb, frame, state)?;
        predicted_blocks.push(predicted);
    }

    Ok(PredictedSuperblock {
        sb_index: (sb.x, sb.y),
        blocks: predicted_blocks,
    })
}

/// Predict a single block.
fn predict_block(
    block: &crate::frame::superblock::Block,
    sb: &Superblock,
    frame: &Frame,
    state: &crate::encoder::state::EncoderState,
) -> Result<PredictedBlock, EncoderError> {
    let sb_origin = sb.origin();
    let block_x = sb_origin.0 + block.x as u32;
    let block_y = sb_origin.1 + block.y as u32;

    let prediction = if block.prediction.is_intra() {
        // Intra prediction
        let intra_mode = block.prediction.as_intra().unwrap();
        predict_intra(intra_mode, block_x, block_y, block.size(), frame)
    } else {
        // Inter prediction (placeholder)
        // In a real implementation, this would:
        // 1. Get reference frame from state
        // 2. Apply motion compensation
        // 3. Handle compound prediction
        vec![0; (block.width() * block.height()) as usize]
    };

    Ok(PredictedBlock {
        block_index: (block.x, block.y),
        prediction,
    })
}

/// Result of predicting a superblock.
pub struct PredictedSuperblock {
    /// Superblock coordinates.
    pub sb_index: (u32, u32),

    /// Predicted blocks.
    pub blocks: Vec<PredictedBlock>,
}

/// Result of predicting a block.
pub struct PredictedBlock {
    /// Block coordinates within superblock.
    pub block_index: (u8, u8),

    /// Predicted pixel values (flattened).
    pub prediction: Vec<i16>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prediction_mode_classifications() {
        assert!(PredictionMode::DC.is_intra());
        assert!(PredictionMode::Directional(10).is_intra());
        assert!(!PredictionMode::NewMv.is_intra());
        assert!(PredictionMode::NewMv.is_inter());
    }

    #[test]
    fn test_intra_mode_conversion() {
        assert_eq!(PredictionMode::DC.as_intra(), Some(IntraMode::DC));
        assert_eq!(PredictionMode::V.as_intra(), Some(IntraMode::V));
        assert_eq!(PredictionMode::NewMv.as_intra(), None);
    }
}
