//! Film grain analysis.

use crate::{EncoderError, Frame};

/// Characteristics of film grain in a frame.
#[derive(Clone, Debug)]
pub struct GrainCharacteristics {
    /// Average grain strength.
    pub strength: f32,

    /// Grain size (correlation distance).
    pub size: f32,

    /// Grain temporal correlation.
    pub temporal: f32,

    /// Grain variance.
    pub variance: f32,
}

/// Analyze film grain in a frame.
///
/// Detects and characterizes natural film grain for later synthesis.
pub fn analyze_grain(frame: &Frame) -> Result<super::GrainParams, EncoderError> {
    let characteristics = measure_grain_characteristics(frame);

    // Convert to AV1 grain parameters
    let strength_y = (characteristics.strength * 255.0).clamp(0.0, 255.0) as u8;
    let strength_u = (characteristics.strength * 0.5 * 255.0).clamp(0.0, 255.0) as u8;
    let strength_v = (characteristics.strength * 0.5 * 255.0).clamp(0.0, 255.0) as u8;

    let temporal = (characteristics.temporal * 255.0).clamp(0.0, 255.0) as u8;

    Ok(super::GrainParams {
        seed: 0, // Will be set by encoder
        strength_y,
        strength_u,
        strength_v,
        temporal,
        enabled: strength_y > 0 || strength_u > 0 || strength_v > 0,
    })
}

/// Measure grain characteristics in a frame.
fn measure_grain_characteristics(frame: &Frame) -> GrainCharacteristics {
    // Analyze flat areas to estimate grain
    // (This is a simplified approach)

    // Sample some regions
    let samples = sample_flat_regions(frame);

    if samples.is_empty() {
        return GrainCharacteristics {
            strength: 0.0,
            size: 1.0,
            temporal: 0.0,
            variance: 0.0,
        };
    }

    // Calculate variance as a proxy for grain strength
    let variance = calculate_variance(&samples);

    // Estimate grain characteristics
    let strength = (variance / 1000.0).min(1.0);
    let size = estimate_grain_size(&samples);
    let temporal = 0.5; // Would need multiple frames to estimate

    GrainCharacteristics {
        strength,
        size,
        temporal,
        variance,
    }
}

/// Sample pixels from flat regions of the frame.
fn sample_flat_regions(frame: &Frame) -> Vec<u8> {
    let mut samples = Vec::new();

    // Sample center region (often relatively flat)
    let center_x = frame.width / 2;
    let center_y = frame.height / 2;
    let sample_size = 64u32;

    let x_start = center_x.saturating_sub(sample_size / 2);
    let y_start = center_y.saturating_sub(sample_size / 2);
    let x_end = (x_start + sample_size).min(frame.width);
    let y_end = (y_start + sample_size).min(frame.height);

    for y in y_start..y_end {
        for x in x_start..x_end {
            samples.push(frame.get_y(x, y));
        }
    }

    samples
}

/// Calculate variance of samples.
fn calculate_variance(samples: &[u8]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }

    let mean = samples.iter().map(|&s| s as f32).sum::<f32>() / samples.len() as f32;
    let variance = samples.iter().map(|&s| (s as f32 - mean).powi(2)).sum::<f32>() / samples.len() as f32;

    variance
}

/// Estimate grain size (correlation distance).
fn estimate_grain_size(_samples: &[u8]) -> f32 {
    // Simplified: assume medium grain size
    // Real implementation would use autocorrelation
    2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analyze_grain() {
        let frame = Frame::with_dimensions(1920, 1080);
        let result = analyze_grain(&frame);
        assert!(result.is_ok());
        // With uniform frame, grain should be disabled
        assert!(!result.unwrap().enabled);
    }
}
