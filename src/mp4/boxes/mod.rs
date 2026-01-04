//! MP4 box type definitions.
//!
//! MP4 files are structured as a hierarchy of "boxes" (also called atoms).
//! Each box has a header (size + type) and optional payload.

use std::io::{self, Write};

pub mod ftyp;
pub mod mdat;
pub mod mvhd;
pub mod tkhd;
pub mod mdhd;
pub mod hdlr;
pub mod vmhd;
pub mod dinf;
pub mod stbl;
pub mod containers;
pub mod avcc;

pub use ftyp::FtypBox;
pub use mdat::MdatBox;
pub use mvhd::MvhdBox;
pub use tkhd::TkhdBox;
pub use mdhd::MdhdBox;
pub use hdlr::HdlrBox;
pub use vmhd::VmhdBox;
pub use dinf::DinfBox;
pub use stbl::{StblBox, StsdBox, SttsBox, StscBox, StszBox, StcoBox};
pub use containers::{MoovBox, TrakBox, MdiaBox, MinfBox};
pub use avcc::AvcCBox;

/// Four-character box type (e.g., "ftyp", "moov", "mdat")
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxType([u8; 4]);

impl BoxType {
    /// Create a box type from 4 bytes
    pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Self {
        Self([a, b, c, d])
    }

    /// Create from string
    pub fn from_str(s: &str) -> Option<Self> {
        let bytes = s.as_bytes();
        if bytes.len() == 4 {
            Some(Self([bytes[0], bytes[1], bytes[2], bytes[3]]))
        } else {
            None
        }
    }

    /// Get as bytes
    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }
}

/// Common box types
pub mod types {
    use super::BoxType;

    pub const FTYP: BoxType = BoxType::new(b'f', b't', b'y', b'p');
    pub const MOOV: BoxType = BoxType::new(b'm', b'o', b'o', b'v');
    pub const MDAT: BoxType = BoxType::new(b'm', b'd', b'a', b't');
    pub const FREE: BoxType = BoxType::new(b'f', b'r', b'e', b'e');
    pub const SKIP: BoxType = BoxType::new(b's', b'k', b'i', b'p');

    pub const MVHD: BoxType = BoxType::new(b'm', b'v', b'h', b'd');
    pub const TRAK: BoxType = BoxType::new(b't', b'r', b'a', b'k');
    pub const MDIA: BoxType = BoxType::new(b'm', b'd', b'i', b'a');
    pub const MINF: BoxType = BoxType::new(b'm', b'i', b'n', b'f');
    pub const STBL: BoxType = BoxType::new(b's', b't', b'b', b'l');
    pub const STSD: BoxType = BoxType::new(b's', b't', b's', b'd');
    pub const AV01: BoxType = BoxType::new(b'a', b'v', b'0', b'1');
    pub const AVC1: BoxType = BoxType::new(b'a', b'v', b'c', b'1');

    pub const TKHD: BoxType = BoxType::new(b't', b'k', b'h', b'd');
    pub const MDHD: BoxType = BoxType::new(b'm', b'd', b'h', b'd');
    pub const HDLR: BoxType = BoxType::new(b'h', b'd', b'l', b'r');
    pub const VMHD: BoxType = BoxType::new(b'v', b'm', b'h', b'd');
    pub const DINF: BoxType = BoxType::new(b'd', b'i', b'n', b'f');
    pub const DREF: BoxType = BoxType::new(b'd', b'r', b'e', b'f');
    pub const URL:  BoxType = BoxType::new(b'u', b'r', b'l', b' ');

    pub const STTS: BoxType = BoxType::new(b's', b't', b't', b's');
    pub const STSC: BoxType = BoxType::new(b's', b't', b's', b'c');
    pub const STSZ: BoxType = BoxType::new(b's', b't', b's', b'z');
    pub const STCO: BoxType = BoxType::new(b's', b't', b'c', b'o');

    pub const MVEX: BoxType = BoxType::new(b'm', b'v', b'e', b'x');
    pub const TREX: BoxType = BoxType::new(b't', b'r', b'e', b'x');
}

/// MP4 box header
#[derive(Clone, Copy, Debug)]
pub struct BoxHeader {
    /// Box size in bytes (including header)
    pub size: u32,

    /// Box type (4CC)
    pub box_type: BoxType,
}

impl BoxHeader {
    /// Size of the box header
    pub const HEADER_SIZE: u32 = 8;

    /// Create a new box header
    pub fn new(size: u32, box_type: BoxType) -> Self {
        Self { size, box_type }
    }

    /// Write box header to a writer
    pub fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.size.to_be_bytes())?;
        writer.write_all(&self.box_type.as_bytes())
    }
}

/// Base trait for MP4 boxes
pub trait Mp4Box {
    /// Get the box type
    fn box_type(&self) -> BoxType;

    /// Get the box size (including header)
    fn box_size(&self) -> u32;

    /// Write the box (including header) to a writer
    fn write<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        let header = BoxHeader::new(self.box_size(), self.box_type());
        header.write(writer)?;
        self.write_payload(writer)
    }

    /// Write the box payload (data after header)
    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_box_type_from_str() {
        assert_eq!(BoxType::from_str("ftyp"), Some(types::FTYP));
        assert_eq!(BoxType::from_str("moov"), Some(types::MOOV));
        assert_eq!(BoxType::from_str("mdat"), Some(types::MDAT));
    }

    #[test]
    fn test_box_type_bytes() {
        let ftyp = types::FTYP;
        assert_eq!(ftyp.as_bytes(), [b'f', b't', b'y', b'p']);
    }
}
