//! Composite box containers (trak, mdia, minf, moov)

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};
use super::TkhdBox;

/// Track Box (trak)
#[derive(Clone, Debug)]
pub struct TrakBox {
    pub tkhd: TkhdBox,
    pub mdia: MdiaBox,
}

impl TrakBox {
    pub fn new_video(track_id: u32, width: u32, height: u32, duration: u64, timescale: u32) -> Self {
        Self {
            tkhd: TkhdBox::new_video(track_id, width, height, duration),
            mdia: MdiaBox::new_video(width, height, duration, timescale),
        }
    }
}

impl Mp4Box for TrakBox {
    fn box_type(&self) -> BoxType {
        types::TRAK
    }

    fn box_size(&self) -> u32 {
        8 + self.tkhd.box_size() + self.mdia.box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.tkhd.write(writer)?;
        self.mdia.write(writer)?;
        Ok(())
    }
}

/// Media Information Box (mdia)
#[derive(Clone, Debug)]
pub struct MdiaBox {
    pub mdhd: super::MdhdBox,
    pub hdlr: super::HdlrBox,
    pub minf: MinfBox,
}

impl MdiaBox {
    pub fn new_video(width: u32, height: u32, duration: u64, timescale: u32) -> Self {
        Self {
            mdhd: super::MdhdBox::new_video(timescale, duration),
            hdlr: super::HdlrBox::new_video(),
            minf: MinfBox::new_video(width, height),
        }
    }

    pub fn with_stbl(mut self, stbl: super::StblBox) -> Self {
        self.minf.stbl = stbl;
        self
    }
}

impl Mp4Box for MdiaBox {
    fn box_type(&self) -> BoxType {
        types::MDIA
    }

    fn box_size(&self) -> u32 {
        8 + self.mdhd.box_size() + self.hdlr.box_size() + self.minf.box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.mdhd.write(writer)?;
        self.hdlr.write(writer)?;
        self.minf.write(writer)?;
        Ok(())
    }
}

/// Media Information Box (minf)
#[derive(Clone, Debug)]
pub struct MinfBox {
    pub vmhd: super::VmhdBox,
    pub dinf: super::DinfBox,
    pub stbl: super::StblBox,
}

impl MinfBox {
    pub fn new_video(width: u32, height: u32) -> Self {
        Self {
            vmhd: super::VmhdBox::new(),
            dinf: super::DinfBox::new(),
            stbl: super::StblBox::new(width, height, 1, 90000), // Default timescale 90kHz
        }
    }
}

impl Mp4Box for MinfBox {
    fn box_type(&self) -> BoxType {
        types::MINF
    }

    fn box_size(&self) -> u32 {
        8 + self.vmhd.box_size() + self.dinf.box_size() + self.stbl.box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.vmhd.write(writer)?;
        self.dinf.write(writer)?;
        self.stbl.write(writer)?;
        Ok(())
    }
}

/// Movie Box (moov)
#[derive(Clone, Debug)]
pub struct MoovBox {
    pub mvhd: super::MvhdBox,
    pub trak: TrakBox,
}

impl MoovBox {
    pub fn new_video(width: u32, height: u32, duration: u64, timescale: u32) -> Self {
        Self {
            mvhd: super::MvhdBox::new_video(timescale, duration),
            trak: TrakBox::new_video(1, width, height, duration, timescale),
        }
    }

    pub fn with_stbl(mut self, stbl: super::StblBox) -> Self {
        self.trak.mdia.minf.stbl = stbl;
        self
    }
}

impl Mp4Box for MoovBox {
    fn box_type(&self) -> BoxType {
        types::MOOV
    }

    fn box_size(&self) -> u32 {
        8 + self.mvhd.box_size() + self.trak.box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.mvhd.write(writer)?;
        self.trak.write(writer)?;
        Ok(())
    }
}
