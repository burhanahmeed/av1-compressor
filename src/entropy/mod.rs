//! Entropy encoding (multi-symbol arithmetic coding).

mod arithmetic;
mod context;
mod symbol;

pub use arithmetic::{ArithmeticEncoder, CdfTable};
pub use context::ContextModel;
pub use symbol::{Symbol, SymbolFreq};

use crate::{EncoderError, FrameType};
use crate::quantization::QuantizedSuperblock;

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
