//! Core frame type definitions.

use super::{Pixel, Diff};

/// AV1 frame types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FrameType {
    /// Key frame (I-frame) - fully independent, uses only intra prediction.
    Key,

    /// Inter frame (P-frame) - predicts from past frames.
    Inter,

    /// Bi-directional frame - can reference both past and future frames.
    BiDir,

    /// Switch frame - allows random access without full keyframe overhead.
    Switch,

    /// Show existing frame - zero-bit frame that displays a previous frame.
    ShowExisting,
}

impl FrameType {
    /// Returns true if this is a key frame.
    pub fn is_key(self) -> bool {
        matches!(self, FrameType::Key)
    }

    /// Returns true if this frame uses inter prediction.
    pub fn is_inter(self) -> bool {
        matches!(self, FrameType::Inter | FrameType::BiDir)
    }

    /// Returns true if this frame uses only intra prediction.
    pub fn is_intra(self) -> bool {
        matches!(self, FrameType::Key | FrameType::Switch)
    }
}

/// YUV 4:2:0 input frame.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Frame width in pixels.
    pub width: u32,

    /// Frame height in pixels.
    pub height: u32,

    /// Y (luma) plane.
    pub y_plane: Plane,

    /// U (chroma) plane.
    pub u_plane: Plane,

    /// V (chroma) plane.
    pub v_plane: Plane,
}

impl Frame {
    /// Create a new frame from YUV data.
    pub fn new(
        width: u32,
        height: u32,
        y_plane: Plane,
        u_plane: Plane,
        v_plane: Plane,
    ) -> Self {
        Self {
            width,
            height,
            y_plane,
            u_plane,
            v_plane,
        }
    }

    /// Create a new empty frame with the given dimensions.
    pub fn with_dimensions(width: u32, height: u32) -> Self {
        let y_cfg = PlaneConfig::new(width, height);
        let uv_cfg = PlaneConfig::new(width / 2, height / 2);

        Self {
            width,
            height,
            y_plane: Plane::new(y_cfg),
            u_plane: Plane::new(uv_cfg),
            v_plane: Plane::new(uv_cfg),
        }
    }

    /// Get the Y plane dimensions.
    pub fn y_dims(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Get the UV plane dimensions (subsampled).
    pub fn uv_dims(&self) -> (u32, u32) {
        (self.width / 2, self.height / 2)
    }

    /// Get a sample from the Y plane at the given coordinates.
    pub fn get_y(&self, x: u32, y: u32) -> Pixel {
        self.y_plane.get(x, y)
    }

    /// Set a sample in the Y plane at the given coordinates.
    pub fn set_y(&mut self, x: u32, y: u32, value: Pixel) {
        self.y_plane.set(x, y, value);
    }

    /// Get a sample from the U plane at the given coordinates.
    pub fn get_u(&self, x: u32, y: u32) -> Pixel {
        self.u_plane.get(x, y)
    }

    /// Set a sample in the U plane at the given coordinates.
    pub fn set_u(&mut self, x: u32, y: u32, value: Pixel) {
        self.u_plane.set(x, y, value);
    }

    /// Get a sample from the V plane at the given coordinates.
    pub fn get_v(&self, x: u32, y: u32) -> Pixel {
        self.v_plane.get(x, y)
    }

    /// Set a sample in the V plane at the given coordinates.
    pub fn set_v(&mut self, x: u32, y: u32, value: Pixel) {
        self.v_plane.set(x, y, value);
    }

    /// Clone this frame (deep copy of all planes).
    pub fn deep_clone(&self) -> Self {
        Self {
            width: self.width,
            height: self.height,
            y_plane: self.y_plane.clone(),
            u_plane: self.u_plane.clone(),
            v_plane: self.v_plane.clone(),
        }
    }
}

/// A single color plane (Y, U, or V).
#[derive(Clone, Debug)]
pub struct Plane {
    /// Plane configuration.
    pub cfg: PlaneConfig,

    /// Sample data (row-major).
    pub data: Vec<Pixel>,
}

impl Plane {
    /// Create a new plane with the given configuration.
    pub fn new(cfg: PlaneConfig) -> Self {
        let stride = cfg.stride;
        let size = (stride * cfg.height) as usize;
        Self {
            cfg,
            data: vec![0; size],
        }
    }

    /// Create a plane from existing data.
    pub fn from_data(cfg: PlaneConfig, data: Vec<Pixel>) -> Self {
        Self { cfg, data }
    }

    /// Get a sample at the given coordinates.
    pub fn get(&self, x: u32, y: u32) -> Pixel {
        let idx = (y * self.cfg.stride + x) as usize;
        self.data[idx]
    }

    /// Set a sample at the given coordinates.
    pub fn set(&mut self, x: u32, y: u32, value: Pixel) {
        let idx = (y * self.cfg.stride + x) as usize;
        self.data[idx] = value;
    }

    /// Get a mutable slice of a row.
    pub fn row_mut(&mut self, y: u32) -> &mut [Pixel] {
        let start = (y * self.cfg.stride) as usize;
        let end = start + self.cfg.width as usize;
        &mut self.data[start..end]
    }

    /// Get an immutable slice of a row.
    pub fn row(&self, y: u32) -> &[Pixel] {
        let start = (y * self.cfg.stride) as usize;
        let end = start + self.cfg.width as usize;
        &self.data[start..end]
    }
}

/// Plane configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaneConfig {
    /// Plane width in pixels.
    pub width: u32,

    /// Plane height in pixels.
    pub height: u32,

    /// Stride in pixels (distance between rows).
    pub stride: u32,
}

impl PlaneConfig {
    /// Create a new plane configuration.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            stride: width, // Default to width (no padding)
        }
    }

    /// Create with custom stride (for aligned/padded data).
    pub fn with_stride(width: u32, height: u32, stride: u32) -> Self {
        Self {
            width,
            height,
            stride,
        }
    }

    /// Get the total size (including stride padding).
    pub fn size(&self) -> usize {
        (self.stride * self.height) as usize
    }

    /// Check if dimensions are valid.
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0 && self.stride >= self.width
    }
}

/// Residual/difference data.
#[derive(Clone)]
pub struct Residual {
    /// Width of the residual block.
    pub width: u32,

    /// Height of the residual block.
    pub height: u32,

    /// Residual data (can be positive or negative).
    pub data: Vec<Diff>,
}

impl Residual {
    /// Create a new residual with the given dimensions.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; (width * height) as usize],
        }
    }

    /// Get a residual value at the given position.
    pub fn get(&self, x: u32, y: u32) -> Diff {
        self.data[(y * self.width + x) as usize]
    }

    /// Set a residual value at the given position.
    pub fn set(&mut self, x: u32, y: u32, value: Diff) {
        self.data[(y * self.width + x) as usize] = value;
    }
}
