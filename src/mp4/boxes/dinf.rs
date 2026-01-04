//! Data Information Box (dinf)
//!
//! Contains data reference information.

use std::io::{self, Write};
use super::{Mp4Box, BoxType, types};

/// Data Information Box
#[derive(Clone, Debug)]
pub struct DinfBox;

impl DinfBox {
    /// Create a new dinf box
    pub fn new() -> Self {
        Self
    }
}

impl Mp4Box for DinfBox {
    fn box_type(&self) -> BoxType {
        types::DINF
    }

    fn box_size(&self) -> u32 {
        // Header + dref box
        8 + dref::DrefBox::new().box_size()
    }

    fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        // Write dref box
        let dref = dref::DrefBox::new();
        dref.write(writer)
    }
}

pub mod dref {
    use std::io::{self, Write};
    use crate::mp4::boxes::{Mp4Box, BoxType, types};

    /// Data Reference Box
    #[derive(Clone, Debug)]
    pub struct DrefBox;

    impl DrefBox {
        /// Create a new dref box
        pub fn new() -> Self {
            Self
        }
    }

    impl Mp4Box for DrefBox {
        fn box_type(&self) -> BoxType {
            types::DREF
        }

        fn box_size(&self) -> u32 {
            // Full box header + entry_count + url box
            8 + 4 + UrlBox::new().box_size()
        }

        fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
            // Version (0) + flags (0)
            let version_and_flags: u32 = 0;
            writer.write_all(&version_and_flags.to_be_bytes())?;

            // Entry count
            writer.write_all(&1u32.to_be_bytes())?;

            // Write url box
            let url = UrlBox::new();
            url.write(writer)?;

            Ok(())
        }
    }

    /// Data Entry URL Box
    #[derive(Clone, Debug)]
    pub struct UrlBox;

    impl UrlBox {
        /// Create a new url box (self-contained)
        pub fn new() -> Self {
            Self
        }
    }

    impl Mp4Box for UrlBox {
        fn box_type(&self) -> BoxType {
            types::URL
        }

        fn box_size(&self) -> u32 {
            // Full box header (flags = 1 means self-contained)
            8
        }

        fn write_payload<W: Write>(&self, writer: &mut W) -> io::Result<()> {
            // Version (0) + flags (1 = data is in this file)
            let version_and_flags: u32 = 1;
            writer.write_all(&version_and_flags.to_be_bytes())?;

            Ok(())
        }
    }
}
