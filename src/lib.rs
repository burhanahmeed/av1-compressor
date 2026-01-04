//! # AV1 Video Compression Library
//!
//! A performant, safe Rust library for compressing video using the AV1 codec.
//!
//! ## Quick Start
//!
//! ```rust,no_run
//! use av1_compressor::{Encoder, EncoderConfig, Frame};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let config = EncoderConfig::builder()
//!     .dimensions(1920, 1080)
//!     .bitrate(5_000_000)
//!     .fps(60, 1)
//!     .build()?;
//!
//! let mut encoder = Encoder::new(config)?;
//! // ... encode frames
//! # Ok(())
//! # }
//! ```

#![warn(missing_docs)]
#![warn(clippy::all)]

// Public API exports
pub use encoder::{Encoder, EncoderConfig, EncoderError, EncodedFrame};
pub use frame::{Frame, FrameType, Plane, PlaneConfig};

// Module declarations
mod encoder;
mod frame;
mod partition;
mod prediction;
mod transform;
mod quantization;
mod filter;
mod entropy;
mod bitstream;
mod tile;
mod filmgrain;

// MP4 I/O module (pure Rust, no external deps)
pub mod mp4;

// H.264 decoder module (baseline profile, I-frames only)
pub mod h264;
