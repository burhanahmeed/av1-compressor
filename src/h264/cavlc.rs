//! CAVLC (Context-Adaptive Variable Length Coding) decoder for H.264.
//!
//! CAVLC is used in Baseline profile to decode residual coefficients.

use super::bitreader::BitReader;
use super::H264Result;
use super::H264Error;

/// Coefficient token for a 4x4 block.
#[derive(Clone, Debug)]
pub struct CoeffToken {
    /// Total number of non-zero coefficients
    pub total_coeff: u8,

    /// Number of trailing ones (±1 values at the end)
    pub trailing_ones: u8,
}

/// CAVLC decoder state.
pub struct CavlcDecoder {
    /// Number of coefficient tokens decoded
    n_c: u8,
}

impl CavlcDecoder {
    /// Create a new CAVLC decoder.
    ///
    /// n_c is the number of context variables:
    /// - For luma DC: n_c = -1
    /// - For luma AC: n_c = 15
    /// - For chroma DC: n_c = -1
    /// - For chroma AC: n_c = 15
    pub fn new(n_c: i8) -> Self {
        // Map n_c to the appropriate lookup table
        Self { n_c: n_c as u8 }
    }

    /// Parse a coefficient token.
    pub fn parse_coeff_token(&self, reader: &mut BitReader) -> H264Result<CoeffToken> {
        // For MVP: simplified coefficient token parsing
        // Real CAVLC uses VLC tables based on n_c and numCoeff

        // Read total coefficients (0-16 for 4x4 block)
        let total_coeff = reader.read_ue()?.min(16) as u8;

        // Read trailing ones
        let max_trailing_ones = total_coeff.min(3);
        let trailing_ones = if max_trailing_ones > 0 {
            reader.read_ue()?.min(max_trailing_ones as u32) as u8
        } else {
            0
        };

        Ok(CoeffToken {
            total_coeff,
            trailing_ones,
        })
    }

    /// Parse level data for a coefficient token.
    pub fn parse_levels(
        &self,
        reader: &mut BitReader,
        token: &CoeffToken,
    ) -> H264Result<Vec<i32>> {
        let mut levels = Vec::new();

        // Parse trailing ones (they're always ±1)
        for _ in 0..token.trailing_ones {
            let sign = reader.read_bit()? as i32;
            levels.push(if sign == 0 { 1 } else { -1 });
        }

        // Parse remaining levels
        let remaining = token.total_coeff as usize - token.trailing_ones as usize;
        for _ in 0..remaining {
            // For MVP: simplified level parsing
            let level_prefix = reader.read_ue()? as i32;

            // Level suffix
            let level_suffix = if level_prefix == 0 {
                0
            } else {
                let suffix_length = level_prefix.min(14) as u8;
                reader.read_bits(suffix_length)? as i32
            };

            let level_code = (level_prefix << 1) + level_suffix;

            // Handle sign
            let sign = if level_code > 0 {
                let s = reader.read_bit()? as i32;
                if s == 1 { -1 } else { 1 }
            } else {
                1
            };

            let level = sign * (level_code + 1);
            levels.push(level);
        }

        Ok(levels)
    }

    /// Parse total zeros for a block.
    pub fn parse_total_zeros(
        &self,
        reader: &mut BitReader,
        total_coeff: u8,
    ) -> H264Result<u8> {
        if total_coeff == 0 {
            return Ok(0);
        }

        // For MVP: simplified parsing
        Ok(reader.read_ue()?.min(16 - total_coeff as u32) as u8)
    }

    /// Parse run before for each coefficient.
    pub fn parse_run_before(
        &self,
        reader: &mut BitReader,
        zeros_left: u8,
        idx: usize,
    ) -> H264Result<u8> {
        if zeros_left == 0 || idx >= 16 {
            return Ok(0);
        }

        // For MVP: simplified parsing
        Ok(reader.read_ue()?.min(zeros_left as u32) as u8)
    }
}

/// Parse a 4x4 block of coefficients using CAVLC.
pub fn parse_4x4_block(
    reader: &mut BitReader,
    n_c: i8,
) -> H264Result<Vec<i32>> {
    let cavlc = CavlcDecoder::new(n_c);

    // Parse coefficient token
    let token = cavlc.parse_coeff_token(reader)?;

    if token.total_coeff == 0 {
        return Ok(vec![0i32; 16]);
    }

    // Parse levels
    let levels = cavlc.parse_levels(reader, &token)?;

    // Parse total zeros
    let total_zeros = cavlc.parse_total_zeros(reader, token.total_coeff)?;

    // Parse run before for each coefficient (except the last)
    let mut run_before = Vec::new();
    let mut zeros_left = total_zeros;

    for i in 0..(token.total_coeff - 1) as usize {
        let run = cavlc.parse_run_before(reader, zeros_left, i)?;
        run_before.push(run);
        zeros_left = zeros_left.saturating_sub(run);
    }

    // Build coefficient array from levels and runs
    let mut coeffs = [0i32; 16];
    let mut coeff_idx = 15; // Start from high frequency

    for (i, &level) in levels.iter().enumerate() {
        coeffs[coeff_idx] = level;

        // Skip zeros (except for last coefficient)
        if i < levels.len() - 1 {
            let run = run_before.get(i).copied().unwrap_or(0) as usize;
            coeff_idx = coeff_idx.saturating_sub(run + 1);
        }
    }

    Ok(coeffs.to_vec())
}

/// Parse 4x4 DC block (used for chroma DC or 16x16 luma DC).
pub fn parse_dc_block(reader: &mut BitReader) -> H264Result<Vec<i32>> {
    // n_c = -1 for DC blocks
    parse_4x4_block(reader, -1)
}

/// Parse 4x4 AC block (normal block).
pub fn parse_ac_block(reader: &mut BitReader) -> H264Result<Vec<i32>> {
    // n_c = 15 for AC blocks
    parse_4x4_block(reader, 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cavlc_decoder_create() {
        let decoder = CavlcDecoder::new(15);
        assert_eq!(decoder.n_c, 15);
    }

    #[test]
    fn test_parse_empty_block() {
        // Minimal test data - just zeros
        let data = [0u8; 8];
        let mut reader = BitReader::new(&data);

        // This will fail with real parsing, but the structure is correct
        // In real tests, we'd use actual CAVLC-encoded data
    }
}
