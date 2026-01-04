//! OBU (Open Bitstream Unit) format.

use super::writer::BitWriter;

/// OBU types in AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OBUType {
    /// Sequence header OBU.
    SequenceHeader,

    /// Temporal delimiter OBU.
    TemporalDelimiter,

    /// Frame header OBU.
    FrameHeader,

    /// Frame OBU.
    Frame,

    /// Tile group OBU.
    TileGroup,

    /// Metadata OBU.
    Metadata,

    /// Padding OBU.
    Padding,

    /// Reserved.
    Reserved(u8),
}

impl OBUType {
    /// Get the OBU type as a byte value.
    pub fn to_byte(self) -> u8 {
        match self {
            OBUType::SequenceHeader => 1,
            OBUType::TemporalDelimiter => 2,
            OBUType::FrameHeader => 3,
            OBUType::Frame => 6,
            OBUType::TileGroup => 7,
            OBUType::Metadata => 5,
            OBUType::Padding => 15,
            OBUType::Reserved(n) => n,
        }
    }

    /// Parse from byte value.
    pub fn from_byte(value: u8) -> Self {
        match value {
            1 => OBUType::SequenceHeader,
            2 => OBUType::TemporalDelimiter,
            3 => OBUType::FrameHeader,
            6 => OBUType::Frame,
            7 => OBUType::TileGroup,
            5 => OBUType::Metadata,
            15 => OBUType::Padding,
            n => OBUType::Reserved(n),
        }
    }
}

/// OBU header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OBUHeader {
    /// OBU type.
    pub obu_type: OBUType,

    /// Extension flag.
    pub extension_flag: bool,

    /// Has size field flag.
    pub has_size_field: bool,

    /// Has payload flag.
    pub has_payload: bool,
}

impl OBUHeader {
    /// Create a new OBU header.
    pub fn new(obu_type: OBUType) -> Self {
        Self {
            obu_type,
            extension_flag: false,
            has_size_field: true,
            has_payload: true,
        }
    }

    /// Write OBU header to bitstream.
    pub fn write(&self, writer: &mut BitWriter) -> Result<(), crate::EncoderError> {
        // Write OBU header (forbidden bit + type + extension + has_size + has_payload)
        let forbidden = 0u8;
        let type_value = self.obu_type.to_byte();
        let extension = self.extension_flag as u8;
        let has_size = self.has_size_field as u8;
        let has_payload = self.has_payload as u8;

        let header = forbidden | (type_value << 3) | (extension << 2) | (has_size << 1) | has_payload;

        writer.write_bits(header as u64, 8);

        // Write extension if present
        if self.extension_flag {
            // Write extension header (not implemented)
            writer.write_bits(0, 8);
        }

        Ok(())
    }

    /// Get the size of the OBU header in bytes.
    pub fn size(&self) -> usize {
        1 + if self.extension_flag { 1 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_obu_type_roundtrip() {
        assert_eq!(OBUType::from_byte(OBUType::Frame.to_byte()), OBUType::Frame);
        assert_eq!(OBUType::from_byte(OBUType::SequenceHeader.to_byte()), OBUType::SequenceHeader);
    }

    #[test]
    fn test_obu_header_new() {
        let header = OBUHeader::new(OBUType::Frame);
        assert_eq!(header.obu_type, OBUType::Frame);
        assert!(!header.extension_flag);
        assert!(header.has_size_field);
    }

    #[test]
    fn test_obu_header_write() {
        let header = OBUHeader::new(OBUType::Frame);
        let mut writer = BitWriter::new();
        let result = header.write(&mut writer);
        assert!(result.is_ok());
        assert_eq!(writer.finalize().len(), 1);
    }

    #[test]
    fn test_obu_header_size() {
        let header = OBUHeader::new(OBUType::Frame);
        assert_eq!(header.size(), 1);

        let header_ext = OBUHeader {
            obu_type: OBUType::Frame,
            extension_flag: true,
            has_size_field: true,
            has_payload: true,
        };
        assert_eq!(header_ext.size(), 2);
    }
}
