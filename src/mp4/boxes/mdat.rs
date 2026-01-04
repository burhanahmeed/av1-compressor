//! Media Data Box (mdat)
//!
//! The mdat box contains the actual media data (video frames in our case).

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Media Data Box
///
/// Contains raw media data samples.
pub struct MdatBox<'a> {
    /// The media data
    pub data: &'a [u8],
}

impl<'a> MdatBox<'a> {
    /// Create a new mdat box with data
    pub fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    /// Create an empty mdat box (for calculating size before writing)
    pub fn empty() -> MdatBox<'a> {
        Self { data: &[][..] }
    }
}

impl<'a> Mp4Box for MdatBox<'a> {
    fn box_type(&self) -> BoxType {
        types::MDAT
    }

    fn box_size(&self) -> u32 {
        // Header (8) + data length
        8 + self.data.len() as u32
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(self.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mdat_size() {
        let data = b"hello world";
        let mdat = MdatBox::new(data);
        // 8 + 11 = 19
        assert_eq!(mdat.box_size(), 19);
    }

    #[test]
    fn test_mdat_empty() {
        let mdat = MdatBox::empty();
        // 8 + 0 = 8
        assert_eq!(mdat.box_size(), 8);
    }
}
