//! AVC Decoder Configuration Record (avcC box) parsing.
//!
//! The avcC box contains H.264 decoder configuration including SPS and PPS.

use super::Mp4Box;
use std::io::{self, Read};

/// AVC Decoder Configuration Record.
#[derive(Clone, Debug)]
pub struct AvcCBox {
    /// Configuration version
    pub configuration_version: u8,

    /// AVC profile indication
    pub avc_profile: u8,

    /// Profile compatibility
    pub profile_compatibility: u8,

    /// AVC level indication
    pub avc_level: u8,

    /// Length of NAL unit length field minus 1
    pub length_size_minus_one: u8,

    /// Number of SPS
    pub num_sps: u8,

    /// SPS NAL units (with length prefix stripped)
    pub sps: Vec<Vec<u8>>,

    /// Number of PPS
    pub num_pps: u8,

    /// PPS NAL units (with length prefix stripped)
    pub pps: Vec<Vec<u8>>,
}

impl AvcCBox {
    /// Parse avcC box from raw data.
    pub fn parse(data: &[u8]) -> io::Result<Self> {
        let mut reader = io::Cursor::new(data);

        // Read fixed header
        let configuration_version = read_u8(&mut reader)?;
        let avc_profile = read_u8(&mut reader)?;
        let profile_compatibility = read_u8(&mut reader)?;
        let avc_level = read_u8(&mut reader)?;
        let length_size_minus_one = read_u8(&mut reader)? & 0x03;

        // Read SPS
        let num_sps = read_u8(&mut reader)? & 0x1F;
        let mut sps = Vec::new();

        for _ in 0..num_sps {
            let sps_len = read_u16(&mut reader)? as usize;
            let mut sps_data = vec![0u8; sps_len];
            reader.read_exact(&mut sps_data)?;
            sps.push(sps_data);
        }

        // Read PPS
        let num_pps = read_u8(&mut reader)?;
        let mut pps = Vec::new();

        for _ in 0..num_pps {
            let pps_len = read_u16(&mut reader)? as usize;
            let mut pps_data = vec![0u8; pps_len];
            reader.read_exact(&mut pps_data)?;
            pps.push(pps_data);
        }

        Ok(AvcCBox {
            configuration_version,
            avc_profile,
            profile_compatibility,
            avc_level,
            length_size_minus_one,
            num_sps,
            sps,
            num_pps,
            pps,
        })
    }

    /// Get the NAL unit length field size in bytes.
    pub fn nal_length_size(&self) -> u8 {
        self.length_size_minus_one + 1
    }
}

fn read_u8<R: Read>(reader: &mut R) -> io::Result<u8> {
    let mut buf = [0u8; 1];
    reader.read_exact(&mut buf)?;
    Ok(buf[0])
}

fn read_u16<R: Read>(reader: &mut R) -> io::Result<u16> {
    let mut buf = [0u8; 2];
    reader.read_exact(&mut buf)?;
    Ok(u16::from_be_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_avcc_parse_minimal() {
        // Minimal avcC box data with one SPS and one PPS
        let data = [
            0x01,             // configurationVersion
            0x42,             // AVCProfileIndication (Baseline)
            0x00,             // profile_compatibility
            0x1E,             // AVCLevelIndication
            0xFF,             // lengthSizeMinusOne (all bits set)
            0xE1,             // num_sps (5 bits = 1)
            0x00, 0x08,       // sps length (8)
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x80, 0x0A,  // SPS data (NAL header + some data)
            0x01,             // num_pps (1)
            0x00, 0x04,       // pps length (4)
            0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, 0x3C, 0x80,  // PPS data (NAL header + some data)
        ];

        let avcc = AvcCBox::parse(&data).unwrap();
        assert_eq!(avcc.configuration_version, 1);
        assert_eq!(avcc.avc_profile, 0x42);
        assert_eq!(avcc.num_sps, 1);
        assert_eq!(avcc.sps.len(), 1);
        assert_eq!(avcc.num_pps, 1);
        assert_eq!(avcc.pps.len(), 1);
    }
}
