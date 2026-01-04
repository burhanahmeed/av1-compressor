//! Sample Table Box (stbl) and sub-boxes.
//!
//! Contains sample information: timing, size, location, and format.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};
use crate::mp4::av1c::Av1CBox;

/// Sample Table Box
#[derive(Clone, Debug)]
pub struct StblBox {
    pub stsd: StsdBox,
    pub stts: SttsBox,
    pub stsc: StscBox,
    pub stsz: StszBox,
    pub stco: StcoBox,
}

impl StblBox {
    pub fn new(width: u32, height: u32, num_frames: u32, timescale: u32) -> Self {
        Self {
            stsd: StsdBox::new_av1(width, height),
            stts: SttsBox::new_constant(timescale),
            stsc: StscBox::new_single_chunk(),
            stsz: StszBox::new(),
            stco: StcoBox::new(),
        }
    }

    pub fn with_frame_sizes(mut self, frame_sizes: &[u32], data_offset: u64) -> Self {
        self.stsz = StszBox::with_sizes(frame_sizes);
        self.stco = StcoBox::with_offset(data_offset);
        self
    }
}

impl Mp4Box for StblBox {
    fn box_type(&self) -> BoxType {
        types::STBL
    }

    fn box_size(&self) -> u32 {
        8 + self.stsd.box_size() + self.stts.box_size() + self.stsc.box_size()
            + self.stsz.box_size() + self.stco.box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        self.stsd.write(writer)?;
        self.stts.write(writer)?;
        self.stsc.write(writer)?;
        self.stsz.write(writer)?;
        self.stco.write(writer)?;
        Ok(())
    }
}

/// Sample Description Box (stsd)
#[derive(Clone, Debug)]
pub struct StsdBox {
    pub width: u32,
    pub height: u32,
    pub av1c: Av1CBox,
}

impl StsdBox {
    pub fn new_av1(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            av1c: Av1CBox::new_main_profile(),
        }
    }
}

impl Mp4Box for StsdBox {
    fn box_type(&self) -> BoxType {
        types::STSD
    }

    fn box_size(&self) -> u32 {
        // Full box header (8) + entry_count (4) + av01 entry
        8 + 4 + av01_entry_size(self.width, self.height, &self.av1c)
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (0)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Entry count
        writer.write_all(&1u32.to_be_bytes())?;

        // Write AV01 sample entry
        write_av01_entry(writer, self.width, self.height, &self.av1c)?;

        Ok(())
    }
}

/// Time-to-Sample Box (stts)
#[derive(Clone, Debug)]
pub struct SttsBox {
    pub sample_count: u32,
    pub sample_delta: u32,
}

impl SttsBox {
    pub fn new_constant(timescale: u32) -> Self {
        Self {
            sample_count: 1,  // Will be updated when we know frame count
            sample_delta: timescale, // 1 second per frame (for 1 fps, adjust for actual fps)
        }
    }

    pub fn with_fps(mut self, fps_num: u32, fps_den: u32, timescale: u32) -> Self {
        // sample_delta = timescale / fps
        self.sample_delta = (timescale * fps_den) / fps_num;
        self
    }

    pub fn with_frame_count(mut self, count: u32) -> Self {
        self.sample_count = count;
        self
    }
}

impl Mp4Box for SttsBox {
    fn box_type(&self) -> BoxType {
        types::STTS
    }

    fn box_size(&self) -> u32 {
        // Full box header (8) + entry_count (4) + one entry (8)
        8 + 4 + 8
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (0)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Entry count
        writer.write_all(&1u32.to_be_bytes())?;

        // Sample count
        writer.write_all(&self.sample_count.to_be_bytes())?;

        // Sample delta
        writer.write_all(&self.sample_delta.to_be_bytes())?;

        Ok(())
    }
}

/// Sample-to-Chunk Box (stsc)
#[derive(Clone, Debug)]
pub struct StscBox;

impl StscBox {
    pub fn new_single_chunk() -> Self {
        Self
    }
}

impl Mp4Box for StscBox {
    fn box_type(&self) -> BoxType {
        types::STSC
    }

    fn box_size(&self) -> u32 {
        // Full box header (8) + entry_count (4) + one entry (12)
        8 + 4 + 12
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (0)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Entry count
        writer.write_all(&1u32.to_be_bytes())?;

        // First chunk (1)
        writer.write_all(&1u32.to_be_bytes())?;

        // Samples per chunk (all frames in one chunk)
        writer.write_all(&1u32.to_be_bytes())?;

        // Sample description index (1 = first entry in stsd)
        writer.write_all(&1u32.to_be_bytes())?;

        Ok(())
    }
}

/// Sample Size Box (stsz)
#[derive(Clone, Debug)]
pub struct StszBox {
    pub sizes: Vec<u32>,
    pub sample_size: u32,  // 0 = variable sizes
}

impl StszBox {
    pub fn new() -> Self {
        Self {
            sizes: Vec::new(),
            sample_size: 0,
        }
    }

    pub fn with_sizes(frame_sizes: &[u32]) -> Self {
        Self {
            sizes: frame_sizes.to_vec(),
            sample_size: 0,
        }
    }
}

impl Mp4Box for StszBox {
    fn box_type(&self) -> BoxType {
        types::STSZ
    }

    fn box_size(&self) -> u32 {
        // Full box header (8) + sample_size (4) + sample_count (4) + sizes
        8 + 4 + 4 + (self.sizes.len() * 4) as u32
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (0)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Sample size (0 = variable)
        writer.write_all(&self.sample_size.to_be_bytes())?;

        // Sample count
        writer.write_all(&(self.sizes.len() as u32).to_be_bytes())?;

        // Sample sizes
        for size in &self.sizes {
            writer.write_all(&size.to_be_bytes())?;
        }

        Ok(())
    }
}

/// Chunk Offset Box (stco)
#[derive(Clone, Debug)]
pub struct StcoBox {
    pub offsets: Vec<u32>,
}

impl StcoBox {
    pub fn new() -> Self {
        Self {
            offsets: vec![0],
        }
    }

    pub fn with_offset(offset: u64) -> Self {
        Self {
            offsets: vec![offset as u32],
        }
    }
}

impl Mp4Box for StcoBox {
    fn box_type(&self) -> BoxType {
        types::STCO
    }

    fn box_size(&self) -> u32 {
        // Full box header (8) + entry_count (4) + offsets
        8 + 4 + (self.offsets.len() * 4) as u32
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (0)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Entry count
        writer.write_all(&(self.offsets.len() as u32).to_be_bytes())?;

        // Offsets
        for offset in &self.offsets {
            writer.write_all(&offset.to_be_bytes())?;
        }

        Ok(())
    }
}

// Helper functions

fn av01_entry_size(width: u32, height: u32, av1c: &Av1CBox) -> u32 {
    // 8 (entry size placeholder) + reserved (6) + data_reference (2) +
    // pre_defined (2) + reserved (2) + width (2) + height (2) + horizres (4) + vertres (4) +
    // reserved (4) + frame_count (2) + compressorname (32) + depth (2) + pre_defined (2) +
    // av1C box size
    8 + 6 + 2 + 2 + 2 + 2 + 2 + 4 + 4 + 4 + 2 + 32 + 2 + 2 + av1c.box_size()
}

fn write_av01_entry<W: Write>(
    writer: &mut W,
    width: u32,
    height: u32,
    av1c: &Av1CBox,
) -> io::Result<()> {
    // Entry size (will be updated, placeholder for now)
    let entry_size = av01_entry_size(width, height, av1c);
    writer.write_all(&entry_size.to_be_bytes())?;

    // Format (AV01)
    writer.write_all(b"AV01")?;

    // Reserved (6 bytes)
    writer.write_all(&[0u8; 6])?;

    // Data reference index
    writer.write_all(&1u16.to_be_bytes())?;

    // Pre-defined (2) + Reserved (2)
    writer.write_all(&0u16.to_be_bytes())?;
    writer.write_all(&0u16.to_be_bytes())?;

    // Width
    writer.write_all(&width.to_be_bytes())?;

    // Height
    writer.write_all(&height.to_be_bytes())?;

    // Horizontal resolution (72 dpi = 0x00480000)
    writer.write_all(&0x00480000u32.to_be_bytes())?;

    // Vertical resolution (72 dpi = 0x00480000)
    writer.write_all(&0x00480000u32.to_be_bytes())?;

    // Reserved (4 bytes)
    writer.write_all(&0u32.to_be_bytes())?;

    // Frame count (1)
    writer.write_all(&1u16.to_be_bytes())?;

    // Compressor name (32 bytes, padded)
    let name = b"AV1 Coding\0";
    let mut compressorname = [0u8; 32];
    compressorname[..name.len().min(32)].copy_from_slice(&name[..name.len().min(32)]);
    writer.write_all(&compressorname)?;

    // Depth (24)
    writer.write_all(&0x0018u16.to_be_bytes())?;

    // Pre-defined (-1)
    writer.write_all(&0xFFFFu16.to_be_bytes())?;

    // Write av1C configuration box
    av1c.write(writer)?;

    Ok(())
}
