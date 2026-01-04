//! Film grain synthesis.

mod analysis;
mod synthesis;

pub use analysis::{analyze_grain, GrainCharacteristics};
pub use synthesis::synthesize_grain;

use crate::{EncoderConfig, EncoderError, Frame};

/// Apply film grain synthesis to a frame.
///
/// 1. Analyze natural film grain in source
/// 2. Remove grain before encoding (saves bits)
/// 3. Store grain parameters in bitstream
/// 4. Decoder re-synthesizes grain at playback
pub fn apply_film_grain(
    frame: &Frame,
    config: &EncoderConfig,
) -> Result<(Frame, GrainParams), EncoderError> {
    if !config.film_grain_enabled {
        return Ok((frame.clone(), GrainParams::default()));
    }

    // Analyze grain characteristics
    let grain = analyze_grain(frame)?;

    // Remove grain for encoding (placeholder)
    let denoised = frame.clone();

    Ok((denoised, grain))
}

/// Film grain parameters.
#[derive(Clone, Debug)]
pub struct GrainParams {
    /// Grain seed.
    pub seed: u64,

    /// Grain strength for Y plane.
    pub strength_y: u8,

    /// Grain strength for U plane.
    pub strength_u: u8,

    /// Grain strength for V plane.
    pub strength_v: u8,

    /// Grain correlation (temporal).
    pub temporal: u8,

    /// Enable flag.
    pub enabled: bool,
}

impl Default for GrainParams {
    fn default() -> Self {
        Self {
            seed: 0,
            strength_y: 0,
            strength_u: 0,
            strength_v: 0,
            temporal: 0,
            enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grain_params_default() {
        let params = GrainParams::default();
        assert!(!params.enabled);
        assert_eq!(params.seed, 0);
    }
}
