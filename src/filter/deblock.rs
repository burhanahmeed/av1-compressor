//! Deblocking filter.

use crate::{EncoderConfig, EncoderError, Frame};

/// Deblocking filter parameters.
#[derive(Clone, Copy, Debug)]
pub struct DeblockParams {
    /// Filter level for Y plane (0-63).
    pub level_y: u8,

    /// Filter level for U plane (0-63).
    pub level_u: u8,

    /// Filter level for V plane (0-63).
    pub level_v: u8,

    /// Sharpness level (0-7).
    pub sharpness: u8,

    /// Edge threshold for filtering.
    pub edge_threshold: u8,
}

impl Default for DeblockParams {
    fn default() -> Self {
        Self {
            level_y: 10,
            level_u: 8,
            level_v: 8,
            sharpness: 0,
            edge_threshold: 8,
        }
    }
}

impl From<&EncoderConfig> for DeblockParams {
    fn from(_config: &EncoderConfig) -> Self {
        Self::default()
    }
}

/// Apply deblocking filter to a frame.
pub fn apply_deblock(frame: &Frame, config: &EncoderConfig) -> Result<Frame, EncoderError> {
    let params = DeblockParams::from(config);

    if params.level_y == 0 && params.level_u == 0 && params.level_v == 0 {
        return Ok(frame.clone());
    }

    let mut result = frame.deep_clone();

    if params.level_y > 0 {
        deblock_plane(&mut result.y_plane, params.level_y, frame.width, frame.height);
    }

    Ok(result)
}

fn deblock_plane(plane: &mut crate::frame::Plane, _level: u8, _width: u32, _height: u32) {
    // Placeholder: actual deblocking would modify the plane
    let _ = plane;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deblock_params_default() {
        let params = DeblockParams::default();
        assert_eq!(params.level_y, 10);
    }
}
