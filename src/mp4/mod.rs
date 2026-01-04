//! MP4 container format support (ISO BMFF - ISO Base Media File Format).
//!
//! This module provides pure Rust MP4 muxing (writing) and demuxing (reading)
//! without any external dependencies.

pub mod boxes;
pub mod muxer;
pub mod parser;
pub mod av1c;

pub use muxer::{Mp4Muxer, Mp4Config, write_mp4};
pub use parser::{Mp4Parser, Mp4File, Mp4Metadata, ParseError, ParseResult, parse_mp4};
pub use av1c::Av1CBox;
