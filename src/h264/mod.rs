//! H.264/AVC Decoder (Baseline Profile, I-frames only)
//!
//! This module provides a minimal H.264 decoder supporting:
//! - Baseline profile
//! - I-frames only (no P/B frames)
//! - 4:2:0 YUV format
//! - CAVLC entropy coding

pub mod nal;
pub mod sps;
pub mod pps;
pub mod slice;
pub mod decoder;
pub mod bitreader;
pub mod motion;
pub mod macroblock;
pub mod cavlc;
pub mod intra;
pub mod transform;

pub use decoder::H264Decoder;
pub use sps::SeqParameterSet;
pub use pps::PicParameterSet;
pub use nal::{NalUnit, NalType};
pub use motion::{MotionVector, ReferenceFrames, MotionCompensation};

/// H.264 decoder result type.
pub type H264Result<T> = Result<T, H264Error>;

/// H.264 decoder errors.
#[derive(Debug)]
pub enum H264Error {
    /// Invalid bitstream data
    InvalidBitstream(String),

    /// Unsupported feature
    UnsupportedFeature(String),

    /// Missing parameter set
    MissingParameterSet(&'static str),

    /// Invalid slice
    InvalidSlice(String),

    /// IO error
    Io(std::io::Error),

    /// Other error
    Other(String),
}

impl From<std::io::Error> for H264Error {
    fn from(err: std::io::Error) -> Self {
        H264Error::Io(err)
    }
}

impl std::fmt::Display for H264Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            H264Error::InvalidBitstream(msg) => write!(f, "Invalid bitstream: {}", msg),
            H264Error::UnsupportedFeature(msg) => write!(f, "Unsupported feature: {}", msg),
            H264Error::MissingParameterSet(name) => write!(f, "Missing parameter set: {}", name),
            H264Error::InvalidSlice(msg) => write!(f, "Invalid slice: {}", msg),
            H264Error::Io(e) => write!(f, "IO error: {}", e),
            H264Error::Other(msg) => write!(f, "Error: {}", msg),
        }
    }
}

impl std::error::Error for H264Error {}

/// Macroblock information.
#[derive(Clone, Debug, Default)]
pub struct Macroblock {
    /// Macroblock address (in raster scan order)
    pub mb_addr: u32,

    /// Macroblock type
    pub mb_type: u32,

    /// QP (quantization parameter)
    pub qp: u8,

    /// Whether this macroblock is coded
    pub coded: bool,

    /// Intra 16x16 prediction mode
    pub intra16x16_pred_mode: Option<u8>,

    /// Intra chroma prediction mode
    pub intra_chroma_pred_mode: u8,

    /// Luma prediction modes for 8x8 blocks (4 modes for 4 sub-blocks)
    pub intra8x8_pred_modes: [u8; 4],

    /// Coded block pattern
    pub cbp: u16,
}

/// Decoded frame information.
#[derive(Clone, Debug)]
pub struct DecodedFrame {
    /// Frame width in pixels
    pub width: u32,

    /// Frame height in pixels
    pub height: u32,

    /// Y plane (luma)
    pub y_plane: Vec<u8>,

    /// U plane (chroma)
    pub u_plane: Vec<u8>,

    /// V plane (chroma)
    pub v_plane: Vec<u8>,

    /// Frame number (POC)
    pub poc: i32,
}

impl DecodedFrame {
    /// Get Y sample at position
    pub fn get_y(&self, x: u32, y: u32) -> u8 {
        if x < self.width && y < self.height {
            self.y_plane[(y * self.width + x) as usize]
        } else {
            0
        }
    }

    /// Set Y sample at position
    pub fn set_y(&mut self, x: u32, y: u32, val: u8) {
        if x < self.width && y < self.height {
            self.y_plane[(y * self.width + x) as usize] = val;
        }
    }

    /// Get U sample at position
    pub fn get_u(&self, x: u32, y: u32) -> u8 {
        let cw = self.width / 2;
        let ch = self.height / 2;
        if x < cw && y < ch {
            self.u_plane[(y * cw + x) as usize]
        } else {
            0
        }
    }

    /// Set U sample at position
    pub fn set_u(&mut self, x: u32, y: u32, val: u8) {
        let cw = self.width / 2;
        let ch = self.height / 2;
        if x < cw && y < ch {
            self.u_plane[(y * cw + x) as usize] = val;
        }
    }

    /// Get V sample at position
    pub fn get_v(&self, x: u32, y: u32) -> u8 {
        let cw = self.width / 2;
        let ch = self.height / 2;
        if x < cw && y < ch {
            self.v_plane[(y * cw + x) as usize]
        } else {
            0
        }
    }

    /// Set V sample at position
    pub fn set_v(&mut self, x: u32, y: u32, val: u8) {
        let cw = self.width / 2;
        let ch = self.height / 2;
        if x < cw && y < ch {
            self.v_plane[(y * cw + x) as usize] = val;
        }
    }

    /// Convert to Frame type
    pub fn to_frame(&self) -> crate::Frame {
        let mut frame = crate::Frame::with_dimensions(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                frame.set_y(x, y, self.get_y(x, y));
            }
        }
        for y in 0..self.height / 2 {
            for x in 0..self.width / 2 {
                frame.set_u(x, y, self.get_u(x, y));
                frame.set_v(x, y, self.get_v(x, y));
            }
        }
        frame
    }
}
