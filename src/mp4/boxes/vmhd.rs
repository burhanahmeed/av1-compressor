//! Video Media Header Box (vmhd)
//!
//! Contains video-specific presentation information.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Video Media Header Box
#[derive(Clone, Debug)]
pub struct VmhdBox {
    /// Graphics mode (copy = 0)
    pub graphicsmode: u16,

    /// Opcolor (R, G, B)
    pub opcolor: (u16, u16, u16),
}

impl VmhdBox {
    /// Create a new default vmhd box
    pub fn new() -> Self {
        Self {
            graphicsmode: 0, // Copy
            opcolor: (0, 0, 0),
        }
    }
}

impl Mp4Box for VmhdBox {
    fn box_type(&self) -> BoxType {
        types::VMHD
    }

    fn box_size(&self) -> u32 {
        // Full box header + graphicsmode + opcolor (3 * u16)
        8 + 2 + 6
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Version (0) + flags (1) for full box, flags set to 1
        let version_and_flags: u32 = 1;
        writer.write_all(&version_and_flags.to_be_bytes())?;

        // Graphics mode
        writer.write_all(&self.graphicsmode.to_be_bytes())?;

        // Opcolor (R, G, B)
        writer.write_all(&self.opcolor.0.to_be_bytes())?;
        writer.write_all(&self.opcolor.1.to_be_bytes())?;
        writer.write_all(&self.opcolor.2.to_be_bytes())?;

        Ok(())
    }
}
