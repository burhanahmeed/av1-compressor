//! Main encoder orchestration.
//!
//! This module contains the core `Encoder` type that coordinates all encoding steps.

pub mod builder;
pub mod state;

pub use builder::EncoderConfig;
pub use state::EncoderState;

use crate::frame::{Frame, FrameType};
use crate::prediction::{IntraMode, predict_intra};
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

/// Mode decision result.
pub struct ModeDecision {
    /// Selected intra mode.
    pub mode: IntraMode,

    /// Predicted pixel values.
    pub prediction: Vec<i16>,

    /// SSE (Sum of Squared Errors) for this mode.
    pub sse: i64,
}

/// Encoded block data for entropy coding.
pub struct EncodedBlock {
    /// Block coordinates in frame.
    pub block_index: (u32, u32),

    /// Selected intra prediction mode.
    pub mode: IntraMode,

    /// Quantized transform coefficients.
    pub coefficients: Vec<i32>,
}

/// Select the best intra mode for a 64x64 block using SSE.
///
/// Tries all 4 basic intra modes (DC, V, H, Smooth) and selects the one
/// with the lowest SSE.
pub fn select_best_intra_mode(
    block_x: u32,
    block_y: u32,
    block_size: u32,
    frame: &Frame,
) -> ModeDecision {
    const BLOCK_SIZE: u32 = 64;

    let modes = [
        IntraMode::DC,
        IntraMode::V,
        IntraMode::H,
        IntraMode::Smooth,
    ];

    let mut best_mode = IntraMode::DC;
    let mut best_sse = i64::MAX;
    let mut best_prediction = Vec::new();

    for mode in modes {
        let prediction = predict_intra(mode, block_x, block_y, block_size, frame);
        let sse = calculate_sse_frame(frame, block_x, block_y, &prediction);

        if sse < best_sse {
            best_sse = sse;
            best_mode = mode;
            best_prediction = prediction;
        }
    }

    ModeDecision {
        mode: best_mode,
        prediction: best_prediction,
        sse: best_sse,
    }
}

/// Calculate SSE (Sum of Squared Errors) between original frame and prediction.
///
/// Only considers pixels within the actual frame bounds.
fn calculate_sse_frame(
    frame: &Frame,
    block_x: u32,
    block_y: u32,
    prediction: &[i16],
) -> i64 {
    let mut sse = 0i64;
    let block_size = 64;

    for dy in 0..block_size {
        for dx in 0..block_size {
            let x = block_x + dx;
            let y = block_y + dy;

            if x < frame.width && y < frame.height {
                let original = frame.get_y(x, y) as i16;
                let pred = prediction[(dy * block_size + dx) as usize];
                let diff = original - pred;
                sse += (diff as i64) * (diff as i64);
            }
        }
    }

    sse
}

/// Calculate residual (original - prediction) for a block.
pub fn calculate_residual(
    frame: &Frame,
    block_x: u32,
    block_y: u32,
    prediction: &[i16],
) -> Vec<i16> {
    let block_size = 64;
    let mut residual = vec![0i16; (block_size * block_size) as usize];

    for dy in 0..block_size {
        for dx in 0..block_size {
            let x = block_x + dx;
            let y = block_y + dy;
            let idx = (dy * block_size + dx) as usize;

            if x < frame.width && y < frame.height {
                let original = frame.get_y(x, y) as i16;
                residual[idx] = original - prediction[idx];
            }
        }
    }

    residual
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

        // Determine frame type (always Key for Phase 1 MVP)
        let frame_type = self.determine_frame_type();

        // Step 1: Partition frame into 64x64 blocks
        use crate::partition::partition_frame;
        let superblocks = partition_frame(&frame, &self.config)?;

        // Step 2-5: Process each superblock
        let mut quantized_blocks = Vec::new();
        let tx_size = crate::transform::TransformSize::Tx64x64;

        for (sb_idx, sb) in superblocks.iter().enumerate() {
            let sb_origin = sb.origin();
            let sb_x = sb_origin.0;
            let sb_y = sb_origin.1;

            // Process each block in the superblock
            for block in &sb.blocks {
                let block_x = sb_x + block.x as u32;
                let block_y = sb_y + block.y as u32;
                let block_size = block.size();

                // Step 2: Mode decision - select best intra mode using SSE
                let mode_decision = select_best_intra_mode(block_x, block_y, block_size, &frame);

                // Step 3: Calculate residual (original - prediction)
                let residual = calculate_residual(&frame, block_x, block_y, &mode_decision.prediction);

                // Step 4: Apply forward DCT transform
                use crate::transform::forward_dct;
                let coefficients = forward_dct(&residual, block_size);

                // Step 5: Quantize coefficients
                use crate::quantization::quantize;
                let quantized = quantize(&coefficients, self.config.base_qindex, tx_size);

                // Store block encoding data for entropy coding
                quantized_blocks.push(EncodedBlock {
                    block_index: (block_x, block_y),
                    mode: mode_decision.mode,
                    coefficients: quantized,
                });
            }
            eprintln!("Processed superblock {}/{}", sb_idx + 1, superblocks.len());
        }

        eprintln!("Step 6: Entropy encoding {} blocks...", quantized_blocks.len());
        // Step 6: Entropy encode all blocks
        use crate::entropy::encode_blocks_with_modes;
        let entropy_data = encode_blocks_with_modes(&quantized_blocks, frame_type)?;
        eprintln!("Step 7: Packing bitstream...");
        // Step 7: Pack into OBU bitstream
        use crate::bitstream::pack_bitstream;
        let bitstream = pack_bitstream(entropy_data, frame_type, &self.config)?;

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
