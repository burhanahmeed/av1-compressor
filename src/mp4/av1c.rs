//! AV1 Codec Configuration Box (av1C)
//!
//! This box describes AV1 codec-specific configuration for MP4 players.
//! It's stored inside the sample description box (stsd).

use std::io::{self, Write};
use super::boxes::{Mp4Box, BoxType, types};

/// AV1 Codec Configuration Box
///
/// Contains decoder configuration information for AV1 video.
/// Defined in AV1-ISOBMFF specification.
#[derive(Clone, Debug)]
pub struct Av1CBox {
    /// AV1 profile (0 = Main, 1 = High, 2 = Professional)
    pub profile: u8,

    /// AV1 level (0-31, where level = index * 2 + 10 for index < 8, or level = index + 4 for index >= 8)
    pub level: u8,

    /// Tier (0 = Main, 1 = High)
    pub tier: u8,

    /// Bit depth (8, 10, or 12)
    pub bit_depth: u8,

    /// Monochrome flag
    pub monochrome: bool,

    /// Chroma subsampling (0 = 4:2:0, 1 = 4:2:2, 2 = 4:4:4)
    pub chroma_subsampling: u8,

    /// Chroma sample position (0 = unknown, 1 = vertical, 2 = colocated)
    pub chroma_sample_position: u8,

    /// Initial presentation delay (in frames)
    pub initial_presentation_delay_present: bool,
    pub initial_presentation_delay: u8,
}

impl Default for Av1CBox {
    fn default() -> Self {
        Self {
            profile: 0,                      // Main profile
            level: 0,                        // Level 2.0 (lowest)
            tier: 0,                         // Main tier
            bit_depth: 8,                    // 8-bit
            monochrome: false,
            chroma_subsampling: 0,           // 4:2:0
            chroma_sample_position: 0,
            initial_presentation_delay_present: false,
            initial_presentation_delay: 0,
        }
    }
}

impl Av1CBox {
    /// Create a new AV1 codec configuration box with default values
    pub fn new() -> Self {
        Self::default()
    }

    /// Create main profile configuration
    pub fn new_main_profile() -> Self {
        Self::default()
    }
}

impl Mp4Box for Av1CBox {
    fn box_type(&self) -> BoxType {
        BoxType::from_str("av1C").unwrap()
    }

    fn box_size(&self) -> u32 {
        // header + 4 bytes config
        8 + 4
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        let mut byte = 0u8;

        // Bits 0-2: profile
        byte |= self.profile & 0x1F;

        // Bit 3: tier
        byte |= (self.tier & 0x01) << 5;

        // Bit 4: monochrome
        if self.monochrome {
            byte |= 1 << 4;
        }

        // Bits 5-6: chroma subsampling
        byte |= ((self.chroma_subsampling & 0x03) << 5) >> 3;

        // Bit 7: initial_presentation_delay_present
        if self.initial_presentation_delay_present {
            byte |= 1 << 7;
        }

        writer.write_all(&[byte])?;

        // Second byte: bit depth
        let byte2 = (self.bit_depth - 8) << 4;
        writer.write_all(&[byte2])?;

        // Third byte: chroma sample position
        writer.write_all(&[self.chroma_sample_position & 0x03])?;

        // Fourth byte: padding/reserved (0xFF)
        writer.write_all(&[0xFF])?;

        Ok(())
    }
}

/// AV1C box type for type system
pub const AV1C: BoxType = BoxType::new(b'a', b'v', b'1', b'C');

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_av1c_default() {
        let av1c = Av1CBox::default();
        assert_eq!(av1c.profile, 0);
        assert_eq!(av1c.level, 0);
        assert_eq!(av1c.bit_depth, 8);
        assert_eq!(av1c.chroma_subsampling, 0);
    }

    #[test]
    fn test_av1c_box_size() {
        let av1c = Av1CBox::new();
        assert_eq!(av1c.box_size(), 12); // 8 + 4
    }
}
