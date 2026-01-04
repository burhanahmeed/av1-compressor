//! Track Header Box (tkhd)
//!
//! Contains track properties: ID, dimensions, type, etc.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Track Header Box
#[derive(Clone, Debug)]
pub struct TkhdBox {
    /// Track ID (1 for video track)
    pub track_id: u32,

    /// Duration in timescale units
    pub duration: u64,

    /// Width
    pub width: u32,

    /// Height
    pub height: u32,

    /// Creation time
    pub creation_time: u64,

    /// Modification time
    pub modification_time: u64,
}

impl TkhdBox {
    /// Create a new tkhd box for video
    pub fn new_video(track_id: u32, width: u32, height: u32, duration: u64) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Self {
            track_id,
            duration,
            width,
            height,
            creation_time: now,
            modification_time: now,
        }
    }
}

impl Mp4Box for TkhdBox {
    fn box_type(&self) -> BoxType {
        types::TKHD
    }

    fn box_size(&self) -> u32 {
        // Full box header + flags + 8 uint32/u64 + matrix
        8 + 4 + 92
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (1) + flags (3 bytes) + TrackID (4 bytes)
        let version_and_flags: u32 = (1 << 24) | 0x07; // Version 1, track enabled
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Creation time
        writer.write_all(&self.creation_time.to_be_bytes())?;

        // Modification time
        writer.write_all(&self.modification_time.to_be_bytes())?;

        // Track ID
        writer.write_all(&self.track_id.to_be_bytes())?;

        // Reserved (4 bytes)
        writer.write_all(&0u32.to_be_bytes())?;

        // Duration
        writer.write_all(&self.duration.to_be_bytes())?;

        // Layer (2) + Alternate Group (2) + Volume (2) + Reserved (2)
        writer.write_all(&[0u8; 8])?;

        // Matrix (36 bytes)
        let matrix: [u32; 9] = [
            0x00010000, 0, 0,
            0, 0x00010000, 0,
            0, 0, 0x40000000,
        ];
        for &m in &matrix {
            writer.write_all(&m.to_be_bytes())?;
        }

        // Width (fixed-point 16.16)
        let width_fixed = (self.width as u32) << 16;
        writer.write_all(&width_fixed.to_be_bytes())?;

        // Height (fixed-point 16.16)
        let height_fixed = (self.height as u32) << 16;
        writer.write_all(&height_fixed.to_be_bytes())?;

        Ok(())
    }
}
