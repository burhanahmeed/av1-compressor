//! In-loop filters (deblock, CDEF, restoration).

pub mod deblock;
pub mod cdef;
pub mod restoration;

pub use deblock::{apply_deblock, DeblockParams};
pub use cdef::{apply_cdef, CdefParams};
pub use restoration::{apply_restoration, RestorationParams};

use crate::{EncoderConfig, EncoderError};

/// Apply all in-loop filters in sequence.
///
/// Filters are applied in order: deblock -> CDEF -> restoration
/// Each filter uses the output of the previous filter.
pub fn apply_all_filters(
    frame: &mut crate::Frame,
    config: &EncoderConfig,
) -> Result<(), EncoderError> {
    // Deblocking filter
    let deblocked = apply_deblock(frame, config)?;

    // CDEF
    let cdefed = apply_cdef(&deblocked, config)?;

    // Loop restoration
    let restored = apply_restoration(&cdefed, config)?;

    // Copy back to frame
    *frame = restored;

    Ok(())
}

/// Filter parameters.
#[derive(Clone, Debug)]
pub struct FilterParams {
    /// Loop filter level (0-63).
    pub level: u8,

    /// Loop filter sharpness (0-7).
    pub sharpness: u8,

    /// Deblock filter deltas for reference frames.
    pub ref_deltas: [i8; 4],

    /// Deblock filter deltas for modes.
    pub mode_deltas: [i8; 2],
}

impl Default for FilterParams {
    fn default() -> Self {
        Self {
            level: 10,
            sharpness: 0,
            ref_deltas: [1, 0, -1, -1],
            mode_deltas: [0, 0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_params_default() {
        let params = FilterParams::default();
        assert_eq!(params.level, 10);
        assert_eq!(params.sharpness, 0);
    }
}
