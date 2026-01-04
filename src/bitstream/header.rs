//! Frame header writing.

use crate::{EncoderConfig, FrameType};
use super::writer::BitWriter;

/// Frame header for AV1.
#[derive(Clone, Debug)]
pub struct FrameHeader {
    /// Frame type.
    pub frame_type: FrameType,

    /// Show existing frame flag.
    pub show_existing_frame: bool,

    /// Frame size.
    pub width: u32,
    pub height: u32,

    /// Render size (may differ from frame size).
    pub render_width: u32,
    pub render_height: u32,

    /// Frame context index.
    pub frame_context_index: u8,

    /// Loop filter level.
    pub loop_filter_level: u8,

    /// Base quantizer index.
    pub base_q_idx: u8,

    /// CDEF damping factor.
    pub cdef_damping: u8,

    /// CDEF bits.
    pub cdef_bits: u8,

    /// Number of tile columns.
    pub tile_cols: u8,

    /// Number of tile rows.
    pub tile_rows: u8,
}

impl FrameHeader {
    /// Create frame header from encoder config.
    pub fn from_config(config: &EncoderConfig, frame_type: FrameType) -> Self {
        Self {
            frame_type,
            show_existing_frame: false,
            width: config.dimensions.0,
            height: config.dimensions.1,
            render_width: config.dimensions.0,
            render_height: config.dimensions.1,
            frame_context_index: 0,
            loop_filter_level: 10,
            base_q_idx: config.base_qindex,
            cdef_damping: 3,
            cdef_bits: 0,
            tile_cols: config.tile_cols,
            tile_rows: config.tile_rows,
        }
    }

    /// Write frame header to bitstream.
    pub fn write(&self, writer: &mut BitWriter) -> Result<(), crate::EncoderError> {
        // Write frame type (2 bits)
        let frame_type_bits = match self.frame_type {
            FrameType::Key => 0,
            FrameType::Inter => 1,
            FrameType::BiDir => 2,
            FrameType::Switch => 3,
            FrameType::ShowExisting => 0,
        };
        writer.write_bits(frame_type_bits, 2);

        // Write show existing frame flag
        writer.write_bit(self.show_existing_frame);

        // Write frame size
        // (In real AV1, this is more complex with size changes)
        if self.frame_type == FrameType::Key || self.show_existing_frame {
            // Write width and height
            writer.write_bits(self.width as u64 - 1, 16);
            writer.write_bits(self.height as u64 - 1, 16);
        }

        // Write render size if different
        if self.render_width != self.width || self.render_height != self.height {
            writer.write_bit(true);
            writer.write_bits(self.render_width as u64 - 1, 16);
            writer.write_bits(self.render_height as u64 - 1, 16);
        } else {
            writer.write_bit(false);
        }

        // Write frame context index
        writer.write_bits(self.frame_context_index as u64, 2);

        // Write loop filter level
        writer.write_bits(self.loop_filter_level as u64, 6);

        // Write base Q index
        writer.write_bits(self.base_q_idx as u64, 8);

        // Write CDEF parameters
        writer.write_bits(self.cdef_damping as u64, 2);
        writer.write_bits(self.cdef_bits as u64, 2);

        // Write tile info
        writer.write_bits(self.tile_cols as u64 - 1, 1);
        writer.write_bits(self.tile_rows as u64 - 1, 1);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_header_from_config() {
        let config = EncoderConfig::default();
        let header = FrameHeader::from_config(&config, FrameType::Key);
        assert_eq!(header.width, 1920);
        assert_eq!(header.height, 1080);
        assert_eq!(header.frame_type, FrameType::Key);
    }

    #[test]
    fn test_frame_header_write() {
        let config = EncoderConfig::default();
        let header = FrameHeader::from_config(&config, FrameType::Key);
        let mut writer = BitWriter::new();
        let result = header.write(&mut writer);
        assert!(result.is_ok());
        assert!(!writer.finalize().is_empty());
    }
}
