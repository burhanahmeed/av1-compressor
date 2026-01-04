//! NAL (Network Abstraction Layer) unit parsing.
//!
//! H.264 bitstream is composed of NAL units.

use super::bitreader::BitReader;
use super::H264Result;

/// NAL unit types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NalType {
    /// Unspecified
    Unspecified = 0,

    /// Coded slice of a non-IDR picture
    Slice = 1,

    /// Coded slice data partition A
    DataPartitionA = 2,

    /// Coded slice data partition B
    DataPartitionB = 3,

    /// Coded slice data partition C
    DataPartitionC = 4,

    /// Coded slice of an IDR picture
    IdrSlice = 5,

    /// Supplemental enhancement information
    Sei = 6,

    /// Sequence parameter set
    Sps = 7,

    /// Picture parameter set
    Pps = 8,

    /// Access unit delimiter
    Aud = 9,

    /// End of sequence
    Eos = 10,

    /// End of stream
    Eob = 11,

    /// Filler data
    Filler = 12,

    /// Sequence parameter set extension
    SpsExt = 13,

    /// Prefix NAL unit
    Prefix = 14,

    /// Subset sequence parameter set
    SubsetSps = 15,

    /// Reserved
    Reserved = 16,
}

impl NalType {
    /// Parse from nal_ref_idc and nal_unit_type
    pub fn from_header(nal_ref_idc: u8, nal_unit_type: u8) -> Option<Self> {
        match nal_unit_type {
            0 => Some(NalType::Unspecified),
            1 => Some(NalType::Slice),
            2 => Some(NalType::DataPartitionA),
            3 => Some(NalType::DataPartitionB),
            4 => Some(NalType::DataPartitionC),
            5 => Some(NalType::IdrSlice),
            6 => Some(NalType::Sei),
            7 => Some(NalType::Sps),
            8 => Some(NalType::Pps),
            9 => Some(NalType::Aud),
            10 => Some(NalType::Eos),
            11 => Some(NalType::Eob),
            12 => Some(NalType::Filler),
            13 => Some(NalType::SpsExt),
            14 => Some(NalType::Prefix),
            15 => Some(NalType::SubsetSps),
            16..=31 => Some(NalType::Reserved),
            _ => None,
        }
    }

    /// Check if this is a VCL NAL unit (video coding layer)
    pub fn is_vcl(&self) -> bool {
        matches!(self, NalType::Slice | NalType::IdrSlice)
    }
}

/// NAL unit header.
#[derive(Clone, Copy, Debug)]
pub struct NalHeader {
    /// Forbidden zero bit (should be 0)
    pub forbidden_zero_bit: bool,

    /// NAL reference IDC
    pub nal_ref_idc: u8,

    /// NAL unit type
    pub nal_unit_type: NalType,
}

impl NalHeader {
    /// Parse from raw data.
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.is_empty() {
            return None;
        }

        let byte = data[0];
        let forbidden_zero_bit = (byte & 0x80) != 0;
        let nal_ref_idc = (byte >> 5) & 0x03;
        let nal_unit_type = byte & 0x1F;

        Some(NalHeader {
            forbidden_zero_bit,
            nal_ref_idc,
            nal_unit_type: NalType::from_header(nal_ref_idc, nal_unit_type)?,
        })
    }
}

/// NAL unit.
#[derive(Clone, Debug)]
pub struct NalUnit {
    /// NAL header
    pub header: NalHeader,

    /// Raw NAL payload (rbsp)
    pub data: Vec<u8>,
}

impl NalUnit {
    /// Parse NAL units from MP4/AVCC format (length-prefixed).
    ///
    /// MP4 files store H.264 data with length prefixes instead of start codes.
    /// Each NAL unit is prefixed by a 4-byte big-endian length field.
    pub fn parse_from_avcc(data: &[u8]) -> Vec<NalUnit> {
        let mut units = Vec::new();
        let mut pos = 0;

        while pos + 4 <= data.len() {
            // Read 4-byte length field (big-endian)
            let nal_size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;

            pos += 4;

            // Check if we have enough data
            if pos + nal_size > data.len() {
                break;
            }

            if nal_size == 0 {
                continue;
            }

            // Parse NAL header
            let nal_data = &data[pos..pos + nal_size];

            if let Some(header) = NalHeader::parse(&nal_data[0..1]) {
                // NAL payload starts after header
                if nal_size > 1 {
                    let payload = &nal_data[1..];
                    let rbsp = Self::rbsp_decode(payload);

                    units.push(NalUnit {
                        header,
                        data: rbsp,
                    });
                } else {
                    // Empty payload (e.g., some SPS/PPS)
                    units.push(NalUnit {
                        header,
                        data: Vec::new(),
                    });
                }
            }

            pos += nal_size;
        }

        units
    }

    /// Parse NAL units, auto-detecting format (AVCC or Annex B).
    ///
    /// Tries AVCC first (length-prefixed, used in MP4), falls back to Annex B (start codes).
    pub fn parse_auto(data: &[u8]) -> Vec<NalUnit> {
        // Try AVCC format first - check if data starts with a length prefix
        // AVCC: [4-byte length][NAL data][4-byte length][NAL data]...
        // Annex B: [0x000001 or 0x00000001][NAL data]...

        if data.len() >= 4 {
            // Check if first 4 bytes look like a length (not a start code)
            let first_bytes = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);

            // If first 4 bytes are a reasonable size (not a start code), try AVCC
            // Start codes are 0x00000001 or 0x000001
            let is_start_code = (data[0] == 0 && data[1] == 0 && data[2] == 0 && data[3] == 1)
                || (data[0] == 0 && data[1] == 0 && data[2] == 1);

            if !is_start_code && first_bytes > 0 && first_bytes <= data.len() as u32 {
                let avcc_units = Self::parse_from_avcc(data);
                if !avcc_units.is_empty() {
                    return avcc_units;
                }
            }
        }

        // Fall back to Annex B format
        Self::parse_from_bitstream(data)
    }

    /// Parse NAL units from raw bitstream data.
    ///
    /// H.264 bitstream uses start codes (0x000001 or 0x00000001).
    pub fn parse_from_bitstream(data: &[u8]) -> Vec<NalUnit> {
        let mut units = Vec::new();
        let mut pos = 0;

        // First pass: find all start code positions
        let mut start_positions = Vec::new();

        while pos < data.len() {
            // Look for 4-byte start code (0x00000001)
            if pos + 4 <= data.len() && data[pos] == 0 && data[pos + 1] == 0
                && data[pos + 2] == 0 && data[pos + 3] == 1 {
                start_positions.push((pos, 4));
                pos += 4;
            }
            // Look for 3-byte start code (0x000001)
            else if pos + 3 <= data.len() && data[pos] == 0 && data[pos + 1] == 0
                && data[pos + 2] == 1 {
                start_positions.push((pos, 3));
                pos += 3;
            } else {
                pos += 1;
            }
        }

        // Second pass: extract NAL units between start codes
        for i in 0..start_positions.len() {
            let (start_pos, start_size) = start_positions[i];

            // NAL header starts after start code
            let nal_header_pos = start_pos + start_size;

            if nal_header_pos >= data.len() {
                break;
            }

            // Find next start code (or end of data)
            let next_pos = if i + 1 < start_positions.len() {
                start_positions[i + 1].0
            } else {
                data.len()
            };

            // Parse NAL header
            if let Some(header) = NalHeader::parse(&data[nal_header_pos..nal_header_pos + 1]) {
                // NAL payload starts after header
                let payload_start = nal_header_pos + 1;
                let payload_end = next_pos;

                // Remove emulation prevention bytes and convert to RBSP
                let rbsp = if payload_end > payload_start {
                    Self::rbsp_decode(&data[payload_start..payload_end])
                } else {
                    Vec::new() // Empty payload
                };

                // Only add if we got data or it's not a Slice type
                if !rbsp.is_empty() || header.nal_unit_type != super::NalType::Slice {
                    units.push(NalUnit {
                        header,
                        data: rbsp,
                    });
                }
            }
        }

        units
    }

    /// Decode RBSP (remove emulation prevention bytes).
    fn rbsp_decode(data: &[u8]) -> Vec<u8> {
        let mut result = Vec::with_capacity(data.len());
        let mut i = 0;

        while i < data.len() {
            if i + 2 < data.len() && data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 3 {
                // Emulation prevention byte - skip it
                result.push(0);
                result.push(0);
                i += 3;
            } else {
                result.push(data[i]);
                i += 1;
            }
        }

        result
    }

    /// Create a bit reader for the payload.
    pub fn bitreader(&self) -> BitReader {
        BitReader::new(&self.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nal_header_parse() {
        // SPS NAL unit: forbidden=0, ref_idc=3, type=7
        // 0 11 00111 = 0x67
        let data = [0x67];
        let header = NalHeader::parse(&data).unwrap();

        assert!(!header.forbidden_zero_bit);
        assert_eq!(header.nal_ref_idc, 3);
        assert_eq!(header.nal_unit_type, NalType::Sps);
    }

    #[test]
    fn test_nal_header_idr_slice() {
        // IDR slice: forbidden=0, ref_idc=3, type=5
        // 0 11 00101 = 0x65
        let data = [0x65];
        let header = NalHeader::parse(&data).unwrap();

        assert!(!header.forbidden_zero_bit);
        assert_eq!(header.nal_ref_idc, 3);
        assert_eq!(header.nal_unit_type, NalType::IdrSlice);
    }

    #[test]
    fn test_parse_nal_units() {
        // Create a simple bitstream with start codes
        let mut bitstream = Vec::new();

        // Add SPS NAL unit
        bitstream.extend_from_slice(&[0, 0, 0, 1]); // Start code
        bitstream.push(0x67); // NAL header for SPS

        // Add PPS NAL unit
        bitstream.extend_from_slice(&[0, 0, 0, 1]); // Start code
        bitstream.push(0x68); // NAL header for PPS

        let units = NalUnit::parse_from_bitstream(&bitstream);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].header.nal_unit_type, NalType::Sps);
        assert_eq!(units[1].header.nal_unit_type, NalType::Pps);
    }

    #[test]
    fn test_rbsp_decode() {
        // Test emulation prevention byte removal
        let data = [0x00, 0x00, 0x03, 0x01, 0x00];
        let decoded = NalUnit::rbsp_decode(&data);

        assert_eq!(decoded, vec![0x00, 0x00, 0x01, 0x00]);
    }

    #[test]
    fn test_parse_avcc() {
        // AVCC format: [4-byte length][NAL data][4-byte length][NAL data]...
        let mut avcc_data = Vec::new();

        // Add SPS NAL unit (length = 1, data = 0x67)
        avcc_data.extend_from_slice(&[0, 0, 0, 1]); // Length
        avcc_data.push(0x67); // NAL header for SPS

        // Add PPS NAL unit (length = 1, data = 0x68)
        avcc_data.extend_from_slice(&[0, 0, 0, 1]); // Length
        avcc_data.push(0x68); // NAL header for PPS

        let units = NalUnit::parse_from_avcc(&avcc_data);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].header.nal_unit_type, NalType::Sps);
        assert_eq!(units[1].header.nal_unit_type, NalType::Pps);
    }

    #[test]
    fn test_parse_auto_avcc() {
        // Test auto-detection with AVCC format
        // Use length=5 which is clearly NOT a start code (start codes are 0x00000001 or 0x000001)
        let mut avcc_data = Vec::new();
        avcc_data.extend_from_slice(&[0, 0, 0, 5]); // Length = 5 (not a start code)
        avcc_data.push(0x67); // SPS header
        avcc_data.extend_from_slice(&[0x00, 0x01, 0x02, 0x03]); // 4 bytes of payload (total 5)

        let units = NalUnit::parse_auto(&avcc_data);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].header.nal_unit_type, NalType::Sps);
    }

    #[test]
    fn test_parse_auto_annex_b() {
        // Test auto-detection with Annex B format
        // Use 3-byte start code which IS a start code
        let mut bitstream = Vec::new();
        bitstream.extend_from_slice(&[0, 0, 1]); // 3-byte start code
        bitstream.push(0x67); // SPS

        let units = NalUnit::parse_auto(&bitstream);
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].header.nal_unit_type, NalType::Sps);
    }
}
