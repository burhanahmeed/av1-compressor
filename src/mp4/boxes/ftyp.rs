//! File Type Box (ftyp)
//!
//! The ftyp box is the first box in an MP4 file and identifies the file type.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// File Type Box
///
/// Contains:
/// - Major brand (e.g., "isom", "avif", "mp42")
/// - Minor version
/// - Compatible brands
pub struct FtypBox {
    /// Major brand identifier
    pub major_brand: BoxType,

    /// Minor version
    pub minor_version: u32,

    /// Compatible brands
    pub compatible_brands: Vec<BoxType>,
}

impl FtypBox {
    /// Create a new ftyp box for AV1
    pub fn new_av1() -> Self {
        Self {
            major_brand: BoxType::from_str("avif").unwrap(),
            minor_version: 0,
            compatible_brands: vec![
                BoxType::from_str("avif").unwrap(),
                BoxType::from_str("mif1").unwrap(),
                BoxType::from_str("miaf").unwrap(),
                BoxType::from_str("iso8").unwrap(),
            ],
        }
    }

    /// Create a new ftyp box for MP4
    pub fn new_mp4() -> Self {
        Self {
            major_brand: BoxType::from_str("isom").unwrap(),
            minor_version: 512,
            compatible_brands: vec![
                BoxType::from_str("isom").unwrap(),
                BoxType::from_str("iso8").unwrap(),
                BoxType::from_str("mp41").unwrap(),
            ],
        }
    }
}

impl Mp4Box for FtypBox {
    fn box_type(&self) -> BoxType {
        types::FTYP
    }

    fn box_size(&self) -> u32 {
        // Header (8) + major_brand (4) + minor_version (4) + compatible_brands (4 * count)
        8 + 4 + 4 + (4 * self.compatible_brands.len() as u32)
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.major_brand.as_bytes())?;
        writer.write_all(&self.minor_version.to_be_bytes())?;

        for brand in &self.compatible_brands {
            writer.write_all(&brand.as_bytes())?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ftyp_av1_size() {
        let ftyp = FtypBox::new_av1();
        // 8 + 4 + 4 + (4 * 4) = 32
        assert_eq!(ftyp.box_size(), 32);
    }

    #[test]
    fn test_ftyp_mp4_size() {
        let ftyp = FtypBox::new_mp4();
        // 8 + 4 + 4 + (4 * 3) = 28
        assert_eq!(ftyp.box_size(), 28);
    }
}
