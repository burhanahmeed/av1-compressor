//! Movie Header Box (mvhd)
//!
//! Contains metadata about the entire movie: timescale, duration, etc.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Movie Header Box
#[derive(Clone, Debug)]
pub struct MvhdBox {
    /// Timescale (units per second)
    pub timescale: u32,

    /// Duration in timescale units
    pub duration: u64,

    /// Creation time
    pub creation_time: u64,

    /// Modification time
    pub modification_time: u64,

    /// Playback rate (fixed-point 16.16)
    pub rate: u32,

    /// Volume (fixed-point 8.8)
    pub volume: u16,
}

impl MvhdBox {
    /// Create a new mvhd box for video
    pub fn new_video(timescale: u32, duration: u64) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        Self {
            timescale,
            duration,
            creation_time: now,
            modification_time: now,
            rate: 0x00010000, // 1.0
            volume: 0,        // No audio
        }
    }
}

impl Mp4Box for MvhdBox {
    fn box_type(&self) -> BoxType {
        types::MVHD
    }

    fn box_size(&self) -> u32 {
        // Full box header (version + flags + 3 uint32 + 1 uint64)
        8 + 4 + 20
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (1) + flags (3 bytes) = 4 bytes
        let version_and_flags: u32 = 1 << 24; // Version 1
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Creation time
        writer.write_all(&self.creation_time.to_be_bytes())?;

        // Modification time
        writer.write_all(&self.modification_time.to_be_bytes())?;

        // Timescale
        writer.write_all(&self.timescale.to_be_bytes())?;

        // Duration
        writer.write_all(&self.duration.to_be_bytes())?;

        // Rate (fixed-point 16.16)
        writer.write_all(&self.rate.to_be_bytes())?;

        // Volume (fixed-point 8.8)
        writer.write_all(&self.volume.to_be_bytes())?;

        // Reserved (2 bytes) + Matrix (36 bytes)
        let reserved: [u8; 10] = [0; 10];
        let matrix: [u32; 9] = [
            0x00010000, 0, 0,
            0, 0x00010000, 0,
            0, 0, 0x40000000,
        ];

        writer.write_all(&reserved)?;
        for &m in &matrix {
            writer.write_all(&m.to_be_bytes())?;
        }

        // Pre-defined (4 bytes)
        writer.write_all(&0u32.to_be_bytes())?;

        Ok(())
    }
}
