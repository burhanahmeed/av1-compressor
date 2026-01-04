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
    /// Parse NAL units from raw bitstream data.
    ///
    /// H.264 bitstream uses start codes (0x000001 or 0x00000001).
    pub fn parse_from_bitstream(data: &[u8]) -> Vec<NalUnit> {
        let mut units = Vec::new();
        let mut pos = 0;

        while pos < data.len() {
            // Find start code
            let start_code = if pos + 4 <= data.len() && &data[pos..pos + 4] == &[0, 0, 0, 1] {
                pos += 4;
                4
            } else if pos + 3 <= data.len() && &data[pos..pos + 3] == &[0, 0, 1] {
                pos += 3;
                3
            } else {
                // Skip to next potential start
                pos += 1;
                continue;
            };

            // Find next start code or end
            let start = pos;
            let mut end = pos;
            while end < data.len() {
                if end + 3 <= data.len() && &data[end..end + 3] == &[0, 0, 1] {
                    break;
                }
                if end + 4 <= data.len() && &data[end..end + 4] == &[0, 0, 0, 1] {
                    break;
                }
                end += 1;
            }

            // Parse NAL header
            if let Some(header) = NalHeader::parse(&data[start..end]) {
                // Remove emulation prevention bytes and convert to RBSP
                let rbsp = Self::rbsp_decode(&data[start + 1..end]);

                units.push(NalUnit {
                    header,
                    data: rbsp,
                });
            }

            pos = end;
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
        let data = [0b01100011];
        let header = NalHeader::parse(&data).unwrap();

        assert!(!header.forbidden_zero_bit);
        assert_eq!(header.nal_ref_idc, 3);
        assert_eq!(header.nal_unit_type, NalType::Sps);
    }

    #[test]
    fn test_nal_header_idr_slice() {
        // IDR slice: forbidden=0, ref_idc=3, type=5
        let data = [0b01100101];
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
}
