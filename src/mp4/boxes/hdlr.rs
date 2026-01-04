//! Handler Reference Box (hdlr)
//!
//! Declares the media handler type (video, audio, etc.).

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Handler Reference Box
#[derive(Clone, Debug)]
pub struct HdlrBox {
    /// Handler type (vide, soun, etc.)
    pub handler_type: BoxType,

    /// Human-readable name
    pub name: String,
}

impl HdlrBox {
    /// Create a new video handler
    pub fn new_video() -> Self {
        Self {
            handler_type: BoxType::from_str("vide").unwrap(),
            name: "VideoHandler".to_string(),
        }
    }
}

impl Mp4Box for HdlrBox {
    fn box_type(&self) -> BoxType {
        types::HDLR
    }

    fn box_size(&self) -> u32 {
        // Full box header + pre-defined + handler_type + reserved + name + null terminator
        8 + 4 + 4 + 12 + self.name.len() as u32 + 1
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (3 bytes)
        let version_and_flags: u32 = 0;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Pre-defined (4 bytes)
        writer.write_all(&0u32.to_be_bytes())?;

        // Handler type
        writer.write_all(&self.handler_type.0)?;

        // Reserved (3 * 4 bytes)
        writer.write_all(&0u32.to_be_bytes())?;
        writer.write_all(&0u32.to_be_bytes())?;
        writer.write_all(&0u32.to_be_bytes())?;

        // Name (null-terminated string)
        writer.write_all(self.name.as_bytes())?;
        writer.write_all(&[0])?; // Null terminator

        Ok(())
    }
}
