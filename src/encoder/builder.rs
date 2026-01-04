//! Encoder configuration and builder.

use crate::{Encoder, EncoderError};
use std::path::Path;

/// Encoder configuration parameters.
#[derive(Clone, Debug, PartialEq)]
pub struct EncoderConfig {
    /// Target bitrate in bits per second.
    pub bitrate: u32,

    /// Frame rate (numerator, denominator).
    pub fps: (u32, u32),

    /// Video dimensions (width, height).
    pub dimensions: (u32, u32),

    /// Quality/Speed preset (0-10, higher = faster).
    pub speed_preset: u8,

    /// Number of tile columns for parallel processing.
    pub tile_cols: u8,

    /// Number of tile rows for parallel processing.
    pub tile_rows: u8,

    /// Enable film grain synthesis.
    pub film_grain_enabled: bool,

    /// Keyframe interval (in frames).
    pub keyframe_interval: u32,

    /// Base quantizer index (0-255).
    pub base_qindex: u8,

    /// Enable CDEF filter.
    pub cdef_enabled: bool,

    /// Enable loop restoration filter.
    pub restoration_enabled: bool,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            bitrate: 5_000_000,      // 5 Mbps
            fps: (30, 1),
            dimensions: (1920, 1080),
            speed_preset: 6,
            tile_cols: 1,
            tile_rows: 1,
            film_grain_enabled: false,
            keyframe_interval: 60,   // 2 seconds at 30fps
            base_qindex: 100,
            cdef_enabled: true,
            restoration_enabled: true,
        }
    }
}

impl EncoderConfig {
    /// Create a new builder for `EncoderConfig`.
    pub fn builder() -> EncoderBuilder {
        EncoderBuilder::new()
    }

    /// Load config from a file.
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, EncoderError> {
        let content = std::fs::read_to_string(path)?;
        // TODO: Parse TOML/JSON config
        let _ = content;
        Ok(Self::default())
    }

    /// Validate configuration parameters.
    pub fn validate(&self) -> Result<(), EncoderError> {
        if self.bitrate == 0 {
            return Err(EncoderError::InvalidConfig("bitrate must be > 0".into()));
        }
        if self.fps.0 == 0 || self.fps.1 == 0 {
            return Err(EncoderError::InvalidConfig("invalid fps".into()));
        }
        if self.dimensions.0 == 0 || self.dimensions.1 == 0 {
            return Err(EncoderError::InvalidConfig("invalid dimensions".into()));
        }
        if self.speed_preset > 10 {
            return Err(EncoderError::InvalidConfig("speed_preset must be 0-10".into()));
        }
        if self.tile_cols == 0 || self.tile_rows == 0 {
            return Err(EncoderError::InvalidConfig("tile counts must be > 0".into()));
        }
        if self.base_qindex > 255 {
            return Err(EncoderError::InvalidConfig("base_qindex must be <= 255".into()));
        }
        Ok(())
    }
}

/// Builder for creating `EncoderConfig`.
#[derive(Debug, Default)]
pub struct EncoderBuilder {
    config: EncoderConfig,
}

impl EncoderBuilder {
    /// Create a new builder with default values.
    pub fn new() -> Self {
        Self {
            config: EncoderConfig::default(),
        }
    }

    /// Set target bitrate.
    pub fn bitrate(mut self, bitrate: u32) -> Self {
        self.config.bitrate = bitrate;
        self
    }

    /// Set frame rate.
    pub fn fps(mut self, numerator: u32, denominator: u32) -> Self {
        self.config.fps = (numerator, denominator);
        self
    }

    /// Set video dimensions.
    pub fn dimensions(mut self, width: u32, height: u32) -> Self {
        self.config.dimensions = (width, height);
        self
    }

    /// Set speed/quality preset.
    pub fn speed_preset(mut self, preset: u8) -> Self {
        self.config.speed_preset = preset.min(10);
        self
    }

    /// Set tile configuration for parallel processing.
    pub fn tiles(mut self, cols: u8, rows: u8) -> Self {
        self.config.tile_cols = cols.max(1);
        self.config.tile_rows = rows.max(1);
        self
    }

    /// Enable or disable film grain synthesis.
    pub fn film_grain(mut self, enabled: bool) -> Self {
        self.config.film_grain_enabled = enabled;
        self
    }

    /// Set keyframe interval.
    pub fn keyframe_interval(mut self, interval: u32) -> Self {
        self.config.keyframe_interval = interval.max(1);
        self
    }

    /// Set base quantizer index.
    pub fn base_qindex(mut self, qindex: u8) -> Self {
        self.config.base_qindex = qindex;
        self
    }

    /// Build the encoder.
    pub fn build(self) -> Result<Encoder, EncoderError> {
        self.config.validate()?;
        Encoder::new(self.config)
    }

    /// Build just the config (without creating encoder).
    pub fn build_config(self) -> Result<EncoderConfig, EncoderError> {
        self.config.validate()?;
        Ok(self.config)
    }
}
