//! Macroblock layer parsing for H.264.

use super::bitreader::BitReader;
use super::H264Result;
use super::H264Error;

/// Macroblock type information.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MbType {
    /// I_4x4 (Intra 4x4)
    I4x4,

    /// I_16x16 (Intra 16x16)
    I16x16 {
        /// Prediction mode
        pred_mode: I16x16PredMode,
        /// Coded block pattern for chroma
        cbp_c: u8,
    },

    /// I_PCM (Intra PCM)
    IPCM,

    /// P_L0_16x16 (P frame, 16x16, list 0 reference)
    P16x16 {
        /// Coded block flag
        coded: bool,
    },

    /// P_L0_16x8 (P frame, 16x8, list 0 reference)
    P16x8,

    /// P_L0_8x16 (P frame, 8x16, list 0 reference)
    P8x16,

    /// P_L0_8x8 (P frame, 8x8, list 0 reference)
    P8x8,

    /// P_8x8ref0 (P frame, 8x8 partitions, reference 0 only)
    P8x8ref0 {
        /// Sub-partition types for the 4 sub-macroblocks
        sub_mb_types: [SubMbType; 4],
    },

    /// P_Skip (Skip macroblock)
    PSkip,
}

/// Sub-macroblock type for P_8x8 and P_8x8ref0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubMbType {
    /// P_8x8 (direct, no motion vector)
    P8x8,

    /// P_8x4 (8x4 partition)
    P8x4,

    /// P_4x8 (4x8 partition)
    P4x8,

    /// P_4x4 (4x4 partition)
    P4x4,

    /// P_L0_8x8 (8x8 with motion vector)
    PDirect,
}

/// Intra 16x16 prediction modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum I16x16PredMode {
    /// Vertical prediction (mode 0)
    Vertical = 0,

    /// Horizontal prediction (mode 1)
    Horizontal = 1,

    /// DC prediction (mode 2)
    Dc = 2,

    /// Plane prediction (mode 3)
    Plane = 3,
}

/// Intra 4x4 prediction modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum I4x4PredMode {
    Vertical = 0,
    Horizontal = 1,
    Dc = 2,
    DiagonalDownLeft = 3,
    DiagonalDownRight = 4,
    VerticalRight = 5,
    HorizontalDown = 6,
    VerticalLeft = 7,
    HorizontalUp = 8,
}

/// Chroma prediction modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromaPredMode {
    Dc = 0,
    Horizontal = 1,
    Vertical = 2,
    Plane = 3,
}

/// Parsed macroblock layer.
#[derive(Clone, Debug)]
pub struct MacroblockLayer {
    /// Macroblock type
    pub mb_type: MbType,

    /// Intra 4x4 prediction modes (16 modes for 16 luma blocks)
    pub intra4x4_pred_modes: Option<[I4x4PredMode; 16]>,

    /// Intra chroma prediction mode
    pub intra_chroma_pred_mode: Option<ChromaPredMode>,

    /// Coded block pattern
    pub cbp: Option<u16>,

    /// Macroblock quantization parameter delta
    pub mb_qp_delta: Option<i32>,

    /// Whether residual data is present
    pub has_residual: bool,
}

impl MacroblockLayer {
    /// Parse macroblock layer for I-slice.
    pub fn parse_i_slice(
        reader: &mut BitReader,
        is_i4x4: bool,
    ) -> H264Result<Self> {
        let mb_type = if is_i4x4 {
            MbType::I4x4
        } else {
            // Parse I_16x16 type
            let val = reader.read_ue()?;
            let pred_mode = match (val & 0x03) as u8 {
                0 => I16x16PredMode::Vertical,
                1 => I16x16PredMode::Horizontal,
                2 => I16x16PredMode::Dc,
                3 => I16x16PredMode::Plane,
                _ => unreachable!(),
            };
            let cbp_c = ((val >> 2) & 0x01) as u8;
            MbType::I16x16 { pred_mode, cbp_c }
        };

        let mut layer = MacroblockLayer {
            mb_type,
            intra4x4_pred_modes: None,
            intra_chroma_pred_mode: None,
            cbp: None,
            mb_qp_delta: None,
            has_residual: false,
        };

        // Parse prediction modes
        if matches!(mb_type, MbType::I4x4) {
            // Intra 4x4 prediction modes
            let mut modes = [I4x4PredMode::Dc; 16];
            for i in 0..16 {
                let pred_mode = Self::parse_intra4x4_pred_mode(reader)?;
                modes[i as usize] = pred_mode;
            }
            layer.intra4x4_pred_modes = Some(modes);
        }

        // Parse intra chroma prediction mode
        layer.intra_chroma_pred_mode = Some(Self::parse_chroma_pred_mode(reader)?);

        // Parse coded block pattern
        if !matches!(mb_type, MbType::IPCM) {
            let cbp = Self::parse_coded_block_pattern(reader, matches!(mb_type, MbType::I4x4))?;
            layer.cbp = Some(cbp);
            layer.has_residual = cbp != 0;
        }

        Ok(layer)
    }

    /// Parse macroblock layer for P-slice.
    pub fn parse_p_slice(
        reader: &mut BitReader,
        is_skip: bool,
    ) -> H264Result<Self> {
        let mb_type = if is_skip {
            MbType::PSkip
        } else {
            // For baseline profile P-slice
            let val = reader.read_ue()?;
            match val {
                0 => MbType::P16x16 { coded: false },
                1 => MbType::P16x16 { coded: true },
                2 => MbType::P16x8,
                3 => MbType::P8x16,
                4 => MbType::P8x8,
                5 => {
                    // P_8x8ref0: parse 4 sub-macroblock types
                    let mut sub_mb_types = [SubMbType::P8x8; 4];
                    for i in 0..4 {
                        let sub_val = reader.read_ue()?;
                        sub_mb_types[i] = match sub_val {
                            0 => SubMbType::P8x8,
                            1 => SubMbType::P8x4,
                            2 => SubMbType::P4x8,
                            3 => SubMbType::P4x4,
                            _ => return Err(H264Error::InvalidSlice(format!("Invalid sub-mb_type: {}", sub_val))),
                        };
                    }
                    MbType::P8x8ref0 { sub_mb_types }
                }
                _ => return Err(H264Error::InvalidSlice(format!("Invalid P-slice mb_type: {}", val))),
            }
        };

        let mut layer = MacroblockLayer {
            mb_type,
            intra4x4_pred_modes: None,
            intra_chroma_pred_mode: None,
            cbp: None,
            mb_qp_delta: None,
            has_residual: false,
        };

        if matches!(mb_type, MbType::PSkip) {
            layer.cbp = Some(0);
            return Ok(layer);
        }

        // For inter macroblocks, we'd parse motion vectors here
        // For MVP, just mark that we need residual data if coded
        if matches!(mb_type, MbType::P16x16 { coded: true }) {
            layer.cbp = Some(0x2F); // All luma blocks coded
            layer.has_residual = true;
        } else if matches!(mb_type, MbType::P8x8) || matches!(mb_type, MbType::P8x8ref0 { .. }) {
            // For P8x8 types, check coded block pattern for transform size 8x8
            // For now, assume no residual data
            layer.cbp = Some(0);
        } else {
            layer.cbp = Some(0);
        }

        Ok(layer)
    }

    /// Parse intra 4x4 prediction mode.
    fn parse_intra4x4_pred_mode(reader: &mut BitReader) -> H264Result<I4x4PredMode> {
        let prev_mode = reader.read_ue()?; // prev_intra4x4_pred_mode_flag

        if prev_mode == 1 {
            // Use most probable mode
            // For MVP, just return DC
            return Ok(I4x4PredMode::Dc);
        }

        // rem_mode_intra4x4_pred_mode
        let mode = reader.read_ue()? as u8;
        if mode > 8 {
            return Err(H264Error::InvalidSlice(format!("Invalid intra 4x4 mode: {}", mode)));
        }

        Ok(match mode {
            0 => I4x4PredMode::Vertical,
            1 => I4x4PredMode::Horizontal,
            2 => I4x4PredMode::Dc,
            3 => I4x4PredMode::DiagonalDownLeft,
            4 => I4x4PredMode::DiagonalDownRight,
            5 => I4x4PredMode::VerticalRight,
            6 => I4x4PredMode::HorizontalDown,
            7 => I4x4PredMode::VerticalLeft,
            8 => I4x4PredMode::HorizontalUp,
            _ => unreachable!(),
        })
    }

    /// Parse chroma prediction mode.
    fn parse_chroma_pred_mode(reader: &mut BitReader) -> H264Result<ChromaPredMode> {
        let mode = reader.read_ue()? as u8;
        if mode > 3 {
            return Err(H264Error::InvalidSlice(format!("Invalid chroma mode: {}", mode)));
        }

        Ok(match mode {
            0 => ChromaPredMode::Dc,
            1 => ChromaPredMode::Horizontal,
            2 => ChromaPredMode::Vertical,
            3 => ChromaPredMode::Plane,
            _ => unreachable!(),
        })
    }

    /// Parse coded block pattern.
    fn parse_coded_block_pattern(reader: &mut BitReader, is_intra: bool) -> H264Result<u16> {
        let cbp = if is_intra {
            // For intra, use different codebook
            let val = reader.read_ue()? as u16;
            match val {
                0 => 0,
                1 => 15,
                2 => 29,
                3 => 44,
                4 => 47,
                5 => 48,
                6 => 58,
                7 => 59,
                8 => 62,
                9 => 63,
                _ => return Err(H264Error::InvalidSlice(format!("Invalid intra CBP: {}", val))),
            }
        } else {
            // For inter
            let val = reader.read_ue()? as u16;
            if val > 47 {
                return Err(H264Error::InvalidSlice(format!("Invalid inter CBP: {}", val)));
            }
            val
        };

        Ok(cbp)
    }

    /// Check if luma block at given index is coded.
    pub fn is_luma_coded(&self, block_idx: u8) -> bool {
        if let Some(cbp) = self.cbp {
            // Luma CBP is in lower 6 bits
            (cbp & (1 << block_idx)) != 0
        } else {
            false
        }
    }

    /// Check if chroma block is coded.
    pub fn is_chroma_coded(&self, is_dc: bool) -> bool {
        if let Some(cbp) = self.cbp {
            if is_dc {
                // DC components - bit 6
                (cbp & 0x40) != 0
            } else {
                // AC components - bit 7
                (cbp & 0x80) != 0
            }
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mb_type_i4x4() {
        let mb_type = MbType::I4x4;
        assert!(matches!(mb_type, MbType::I4x4));
    }

    #[test]
    fn test_mb_type_i16x16() {
        let mb_type = MbType::I16x16 {
            pred_mode: I16x16PredMode::Vertical,
            cbp_c: 0,
        };
        assert!(matches!(mb_type, MbType::I16x16 { .. }));
    }

    #[test]
    fn test_mb_type_pskip() {
        let mb_type = MbType::PSkip;
        assert!(matches!(mb_type, MbType::PSkip));
    }
}
