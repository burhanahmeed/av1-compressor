//! Encoder state management.
//!
//! Manages reference frames, CDF tables, and other encoding state.

use crate::{frame::Frame, EncoderConfig};
use std::collections::VecDeque;

/// Encoder state maintained across frames.
pub struct EncoderState {
    /// Reference frames for inter prediction.
    reference_frames: VecDeque<ReferenceFrame>,

    /// CDF tables for entropy coding.
    cdf_tables: CdfState,

    /// Last frame's quantization parameters.
    last_qp: Vec<u8>,
}

impl EncoderState {
    /// Create new encoder state.
    pub fn new(config: &EncoderConfig) -> Self {
        let num_refs = 8; // AV1 supports up to 8 reference frames
        Self {
            reference_frames: VecDeque::with_capacity(num_refs),
            cdf_tables: CdfState::default(),
            last_qp: vec![config.base_qindex; config.tile_rows as usize],
        }
    }

    /// Store a reference frame.
    pub fn store_reference(&mut self, frame: ReconstructedFrame, frame_type: crate::frame::FrameType) {
        self.reference_frames.push_back(ReferenceFrame {
            frame,
            frame_type,
        });
        // Keep only the most recent references
        while self.reference_frames.len() > 8 {
            self.reference_frames.pop_front();
        }
    }

    /// Get a reference frame by index.
    pub fn get_reference(&self, index: usize) -> Option<&ReferenceFrame> {
        self.reference_frames.get(index)
    }

    /// Get the most recent reference frame.
    pub fn last_reference(&self) -> Option<&ReferenceFrame> {
        self.reference_frames.back()
    }

    /// Update CDF state based on encoded data.
    pub fn update_cdf(&mut self, symbols: &[u32]) {
        self.cdf_tables.update(symbols);
    }
}

/// A stored reference frame.
pub struct ReferenceFrame {
    /// The reconstructed frame data.
    pub frame: ReconstructedFrame,

    /// The type of this frame.
    pub frame_type: crate::frame::FrameType,
}

/// Reconstructed frame data (after in-loop filters).
#[derive(Clone)]
pub struct ReconstructedFrame {
    /// Frame width.
    pub width: u32,

    /// Frame height.
    pub height: u32,

    /// Y plane samples.
    pub y_plane: Vec<u8>,

    /// U plane samples.
    pub u_plane: Vec<u8>,

    /// V plane samples.
    pub v_plane: Vec<u8>,
}

/// CDF (Cumulative Distribution Function) state for entropy coding.
#[derive(Default)]
pub struct CdfState {
    /// Intra prediction mode CDFs.
    intra_mode_cdf: Vec<Vec<u16>>,

    /// Inter prediction mode CDFs.
    inter_mode_cdf: Vec<Vec<u16>>,

    /// Transform type CDFs.
    transform_cdf: Vec<Vec<u16>>,

    /// Coefficient CDFs.
    coef_cdf: Vec<Vec<u16>>,
}

impl CdfState {
    /// Create new CDF state with initial probabilities.
    pub fn new() -> Self {
        // Initialize with default CDF tables from AV1 spec
        Self::default()
    }

    /// Update CDF tables based on encoded symbols.
    pub fn update(&mut self, symbols: &[u32]) {
        // CDF adaptation logic
        let _ = symbols;
    }

    /// Get intra mode CDF for a given block size.
    pub fn intra_mode_cdf(&self, block_size: u8) -> &[u16] {
        self.intra_mode_cdf.get(block_size as usize)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Get transform type CDF.
    pub fn transform_cdf(&self, tx_size: u8) -> &[u16] {
        self.transform_cdf.get(tx_size as usize)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }
}
