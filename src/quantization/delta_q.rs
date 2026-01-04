//! Per-superblock delta-Q quantization adjustment.

use crate::frame::superblock::Superblock;

/// Parameters for delta-Q calculation.
#[derive(Clone, Copy, Debug)]
pub struct DeltaQParams {
    /// Maximum delta-Q value.
    pub max_delta: i8,

    /// Enable delta-Q.
    pub enabled: bool,
}

impl Default for DeltaQParams {
    fn default() -> Self {
        Self {
            max_delta: 15,
            enabled: true,
        }
    }
}

/// Calculate delta-Q for a superblock.
///
/// Delta-Q allows per-superblock quantizer adjustment, which helps
/// allocate bits more efficiently based on local content characteristics.
///
/// # Parameters
/// - `superblock`: Superblock to calculate delta-Q for
/// - `base_qp`: Base quantizer index
/// - `prev_delta_q`: Previous superblock's delta-Q (for temporal smoothing)
///
/// # Returns
/// Delta-Q value in range [-max_delta, max_delta]
pub fn calculate_delta_q(
    superblock: &Superblock,
    base_qp: u8,
    prev_delta_q: i8,
    params: &DeltaQParams,
) -> i8 {
    if !params.enabled {
        return 0;
    }

    // Calculate superblock activity (complexity)
    let activity = calculate_superblock_activity(superblock);

    // Map activity to delta-Q
    // Higher activity -> lower Q (negative delta)
    // Lower activity -> higher Q (positive delta)
    let target_delta = -((activity * params.max_delta as f32 * 2.0 - params.max_delta as f32) as i8);

    // Apply temporal smoothing (don't change too abruptly)
    let smoothing_factor = 0.5f32;
    let smoothed_delta = (target_delta as f32 * smoothing_factor
        + prev_delta_q as f32 * (1.0 - smoothing_factor)) as i8;

    // Clamp to valid range
    smoothed_delta.clamp(-params.max_delta, params.max_delta)
}

/// Calculate activity (complexity) of a superblock.
///
/// Returns a value from 0.0 (simple) to 1.0 (complex).
fn calculate_superblock_activity(superblock: &Superblock) -> f32 {
    // Sum of absolute coefficients as a complexity measure
    let mut activity = 0u64;
    let mut count = 0usize;

    for block in &superblock.blocks {
        for &coeff in &block.coefficients {
            activity += coeff.abs() as u64;
            count += 1;
        }
    }

    if count == 0 {
        return 0.0;
    }

    // Normalize to 0-1 range
    // This is simplified; a real implementation would use more sophisticated metrics
    let avg_activity = activity as f64 / count as f64;
    (avg_activity / 1000.0).min(1.0) as f32
}

/// Apply delta-Q to get the actual Q index for a superblock.
pub fn apply_delta_q(base_qp: u8, delta_q: i8) -> u8 {
    (base_qp as i16 + delta_q as i16).clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_apply_delta_q() {
        assert_eq!(apply_delta_q(100, 10), 110);
        assert_eq!(apply_delta_q(100, -10), 90);
        assert_eq!(apply_delta_q(10, -20), 0); // Clamped to min
        assert_eq!(apply_delta_q(250, 20), 255); // Clamped to max
    }

    #[test]
    fn test_delta_q_params_default() {
        let params = DeltaQParams::default();
        assert_eq!(params.max_delta, 15);
        assert!(params.enabled);
    }
}
