//! Main encoder orchestration.
//!
//! This module contains the core `Encoder` type that coordinates all encoding steps.

pub mod builder;
pub mod state;

pub use builder::EncoderConfig;
pub use state::EncoderState;

use crate::frame::{Frame, FrameType};
use thiserror::Error;

/// Result type for encoding operations.
pub type Result<T> = std::result::Result<T, EncoderError>;

/// Errors that can occur during encoding.
#[derive(Error, Debug)]
pub enum EncoderError {
    /// Invalid configuration parameter.
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    /// Frame dimensions don't match configured dimensions.
    #[error("frame dimension mismatch: expected {expected}x{expected_h}, got {actual}x{actual_h}")]
    DimensionMismatch {
        expected: u32,
        expected_h: u32,
        actual: u32,
        actual_h: u32,
    },

    /// I/O error when reading/writing data.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Bitstream packing error.
    #[error("bitstream error: {0}")]
    Bitstream(String),

    /// Internal encoder error.
    #[error("internal encoder error: {0}")]
    Internal(String),
}

/// Main AV1 encoder.
///
/// The `Encoder` manages the encoding state and coordinates all encoding steps.
pub struct Encoder {
    config: EncoderConfig,
    state: EncoderState,
    frame_count: u64,
}

impl Encoder {
    /// Create a new encoder with the given configuration.
    pub fn new(config: EncoderConfig) -> Result<Self> {
        config.validate()?;
        let state = EncoderState::new(&config);
        Ok(Self {
            config,
            state,
            frame_count: 0,
        })
    }

    /// Encode a single frame.
    ///
    /// # Errors
    /// Returns an error if the frame dimensions don't match the configured dimensions
    /// or if an encoding step fails.
    pub fn encode_frame(&mut self, frame: Frame) -> Result<EncodedFrame> {
        // Validate frame dimensions
        if (frame.width, frame.height) != self.config.dimensions {
            return Err(EncoderError::DimensionMismatch {
                expected: self.config.dimensions.0,
                expected_h: self.config.dimensions.1,
                actual: frame.width,
                actual_h: frame.height,
            });
        }

        // Determine frame type
        let frame_type = self.determine_frame_type();

        // TODO: Implement actual encoding pipeline
        // For now, return placeholder data
        let bitstream = vec![0u8; 1024];

        let encoded = EncodedFrame {
            data: bitstream,
            frame_type,
            pts: self.frame_count,
            is_keyframe: frame_type == FrameType::Key,
        };

        self.frame_count += 1;
        Ok(encoded)
    }

    /// Flush the encoder, producing any pending delayed frames.
    pub fn flush(&mut self) -> Result<Vec<EncodedFrame>> {
        // TODO: Implement delayed frame output
        Ok(vec![])
    }

    /// Get encoder configuration.
    pub fn config(&self) -> &EncoderConfig {
        &self.config
    }

    /// Get current frame count.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    fn determine_frame_type(&self) -> FrameType {
        if self.frame_count == 0 || self.frame_count % self.config.keyframe_interval as u64 == 0 {
            FrameType::Key
        } else {
            FrameType::Inter
        }
    }
}

/// Encoded frame output.
pub struct EncodedFrame {
    /// Compressed data.
    pub data: Vec<u8>,

    /// Frame type.
    pub frame_type: FrameType,

    /// Presentation timestamp.
    pub pts: u64,

    /// Whether this is a keyframe.
    pub is_keyframe: bool,
}
