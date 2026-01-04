//! Media Header Box (mdhd)
//!
//! Contains media-specific timescale and duration information.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Media Header Box
#[derive(Clone, Debug)]
pub struct MdhdBox {
    /// Timescale (units per second)
    pub timescale: u32,

    /// Duration in timescale units
    pub duration: u64,

    /// Creation time
    pub creation_time: u64,

    /// Modification time
    pub modification_time: u64,

    /// Language code (ISO-639-2/T)
    pub language: u16,
}

impl MdhdBox {
    /// Create a new mdhd box for video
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
            language: 0x55C4, // 'und' (undetermined)
        }
    }
}

impl Mp4Box for MdhdBox {
    fn box_type(&self) -> BoxType {
        types::MDHD
    }

    fn box_size(&self) -> u32 {
        // Full box header + version + flags + timescale + duration + language + pre-defined
        8 + 4 + 20
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (1) + flags (3 bytes)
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

        // Language (packed into 5+5+5 bits, plus 1 bit padding)
        // For 'und' = undetermined: 0x55C4
        writer.write_all(&self.language.to_be_bytes())?;

        // Pre-defined (2 bytes)
        writer.write_all(&0u16.to_be_bytes())?;

        Ok(())
    }
}
