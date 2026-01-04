//! Bitstream packing and OBU (Open Bitstream Unit) format.

mod writer;
mod header;
mod obu;

pub use writer::BitWriter;
pub use header::FrameHeader;
pub use obu::{OBUHeader, OBUType};

use crate::{EncoderConfig, EncoderError, FrameType};

/// Pack encoded entropy data into a bitstream.
///
/// Creates OBU (Open Bitstream Units) for AV1 format compliance.
pub fn pack_bitstream(
    entropy_data: Vec<u8>,
    frame_type: FrameType,
    config: &EncoderConfig,
) -> Result<Vec<u8>, EncoderError> {
    let mut writer = BitWriter::new();

    // Write OBU header
    let obu_header = OBUHeader {
        obu_type: if frame_type == FrameType::Key {
            OBUType::Frame
        } else {
            OBUType::Frame
        },
        extension_flag: false,
        has_size_field: true,
        has_payload: true,
    };

    write_obu(&mut writer, &obu_header, &entropy_data)?;

    // Write frame header
    let frame_header = FrameHeader::from_config(config, frame_type);
    write_frame_header(&mut writer, &frame_header)?;

    Ok(writer.finalize())
}

/// Write an OBU (Open Bitstream Unit).
fn write_obu(
    writer: &mut BitWriter,
    header: &OBUHeader,
    payload: &[u8],
) -> Result<(), EncoderError> {
    // Write OBU header
    header.write(writer)?;

    // Write payload size (leb128 encoded)
    write_uleb128(writer, payload.len() as u64)?;

    // Write payload
    for &byte in payload {
        writer.write_bits(byte as u64, 8);
    }

    Ok(())
}

/// Write a frame header.
fn write_frame_header(
    writer: &mut BitWriter,
    header: &FrameHeader,
) -> Result<(), EncoderError> {
    header.write(writer)?;
    Ok(())
}

/// Write unsigned LEB128 encoded integer.
fn write_uleb128(writer: &mut BitWriter, mut value: u64) -> Result<(), EncoderError> {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        writer.write_bits(byte as u64, 8);
        if value == 0 {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pack_bitstream() {
        let config = EncoderConfig::default();
        let entropy_data = vec![0u8; 100];
        let result = pack_bitstream(entropy_data, FrameType::Key, &config);
        assert!(result.is_ok());
        assert!(!result.unwrap().is_empty());
    }
}
