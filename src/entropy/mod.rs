//! Entropy encoding (multi-symbol arithmetic coding).

mod arithmetic;
mod context;
mod symbol;

pub use arithmetic::{ArithmeticEncoder, CdfTable};
pub use context::ContextModel;
pub use symbol::{Symbol, SymbolFreq};

use crate::{EncoderError, FrameType};
use crate::quantization::QuantizedSuperblock;
use crate::encoder::EncodedBlock;
use crate::prediction::IntraMode;

/// Encode a frame using entropy coding.
///
/// Transforms quantized coefficients into a compressed bitstream using
/// multi-symbol arithmetic coding with adaptive CDFs.
pub fn encode_frame_entropy(
    quantized: &[QuantizedSuperblock],
    frame_type: FrameType,
) -> Result<Vec<u8>, EncoderError> {
    let mut encoder = ArithmeticEncoder::new();

    for qsb in quantized {
        encode_superblock(&mut encoder, qsb, frame_type)?;
    }

    Ok(encoder.finalize())
}

/// Encode blocks with intra modes for entropy coding.
///
/// This is used by the main encoding pipeline to encode blocks that have
/// already gone through mode decision, prediction, residual calculation,
/// transform, and quantization.
pub fn encode_blocks_with_modes(
    blocks: &[EncodedBlock],
    _frame_type: FrameType,
) -> Result<Vec<u8>, EncoderError> {
    let mut encoder = ArithmeticEncoder::new();

    // Encode block count (use smaller range for CDF)
    let block_count = blocks.len().min(4096) as u32;
    encoder.encode_symbol(block_count, &CdfTable::uniform(4096));

    for block in blocks {
        // Encode intra mode (4 modes: DC=0, V=1, H=2, Smooth=3)
        let mode_index = match block.mode {
            IntraMode::DC => 0u32,
            IntraMode::V => 1,
            IntraMode::H => 2,
            IntraMode::Smooth => 3,
            _ => 0, // Default to DC for other modes in Phase 1
        };
        encoder.encode_symbol(mode_index, &CdfTable::uniform(4));

        // Encode block coordinates (use smaller range, max 4096x4096)
        let x = block.block_index.0.min(4095) as u32;
        let y = block.block_index.1.min(4095) as u32;
        encoder.encode_symbol(x, &CdfTable::uniform(4096));
        encoder.encode_symbol(y, &CdfTable::uniform(4096));

        // Encode coefficients using run-length and level coding
        encode_coefficients(&mut encoder, &block.coefficients)?;
    }

    Ok(encoder.finalize())
}

/// Encode coefficient data using run-length coding.
fn encode_coefficients(
    encoder: &mut ArithmeticEncoder,
    coefficients: &[i32],
) -> Result<(), EncoderError> {
    // Encode coefficient count
    let count = coefficients.len() as u32;
    encoder.encode_symbol(count.min(4096), &CdfTable::uniform(4096));

    // Encode coefficients using run-length and level coding
    let mut run = 0u32;
    for &coeff in coefficients {
        if coeff == 0 {
            run += 1;
        } else {
            // Encode run length
            if run > 0 {
                encoder.encode_symbol(run.min(256), &CdfTable::run_length());
                run = 0;
            }

            // Encode coefficient level
            let level = coeff.abs() as u32;
            encoder.encode_symbol(level.min(1024), &CdfTable::coef_level());

            // Encode sign
            if coeff > 0 {
                encoder.encode_bit(false);
            } else {
                encoder.encode_bit(true);
            }
        }
    }

    // Encode trailing zeros
    if run > 0 {
        encoder.encode_symbol(run.min(256), &CdfTable::run_length());
    }

    Ok(())
}

/// Encode a single superblock.
fn encode_superblock(
    encoder: &mut ArithmeticEncoder,
    qsb: &QuantizedSuperblock,
    frame_type: FrameType,
) -> Result<(), EncoderError> {
    for block in &qsb.blocks {
        encode_block(encoder, block, frame_type)?;
    }

    Ok(())
}

/// Encode a single block's coefficients.
fn encode_block(
    encoder: &mut ArithmeticEncoder,
    block: &crate::quantization::QuantizedBlock,
    _frame_type: FrameType,
) -> Result<(), EncoderError> {
    // Encode coefficient count
    let count = block.coefficients.len() as u32;
    encoder.encode_symbol(count, &CdfTable::uniform(256));

    // Encode coefficients using run-length and level coding
    let mut run = 0u32;
    for &coeff in &block.coefficients {
        if coeff == 0 {
            run += 1;
        } else {
            // Encode run length
            if run > 0 {
                encoder.encode_symbol(run.min(64), &CdfTable::run_length());
                run = 0;
            }

            // Encode coefficient level
            let level = coeff.abs() as u32;
            encoder.encode_symbol(level, &CdfTable::coef_level());

            // Encode sign
            if coeff > 0 {
                encoder.encode_bit(false);
            } else {
                encoder.encode_bit(true);
            }
        }
    }

    // Encode trailing zeros
    if run > 0 {
        encoder.encode_symbol(run.min(64), &CdfTable::run_length());
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cdf_table_uniform() {
        let cdf = CdfTable::uniform(16);
        assert_eq!(cdf.values.len(), 17); // 16 symbols + 1 for total
    }
}
