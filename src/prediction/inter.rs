//! Inter-frame prediction and motion compensation.

use super::motion::MotionVector;

/// Inter prediction modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InterMode {
    /// Use nearest motion vector.
    NearestMv,

    /// Use near motion vector.
    NearMv,

    /// Use zero motion vector.
    ZeroMv,

    /// Use new motion vector.
    NewMv,

    /// Compound prediction (average of two references).
    Compound,

    /// Compound with warped motion.
    CompoundWarped,
}

impl InterMode {
    /// Check if this mode uses compound prediction.
    pub fn is_compound(self) -> bool {
        matches!(self, InterMode::Compound | InterMode::CompoundWarped)
    }
}

/// Apply inter prediction to a block.
///
/// # Parameters
/// - `mode`: Inter prediction mode
/// - `mv`: Motion vector
/// - `x`: Block X coordinate
/// - `y`: Block Y coordinate
/// - `size`: Block size
/// - `reference`: Reference frame
///
/// # Returns
/// Predicted pixel values for the block.
pub fn predict_inter(
    mode: InterMode,
    mv: &MotionVector,
    x: u32,
    y: u32,
    size: u32,
    reference: &crate::Frame,
) -> Vec<i16> {
    // Calculate source position from motion vector
    // Note: MV is in 1/8 pixel units
    let src_x = (x as i16 * 8 + mv.x) as f64 / 8.0;
    let src_y = (y as i16 * 8 + mv.y) as f64 / 8.0;

    let mut prediction = vec![0i16; (size * size) as usize];

    // Clamp to frame bounds
    let src_x = src_x.clamp(0.0, (reference.width - 1) as f64);
    let src_y = src_y.clamp(0.0, (reference.height - 1) as f64);

    match mode {
        InterMode::ZeroMv => {
            // No motion - just copy from reference at same position
            for py in 0..size {
                for px in 0..size {
                    let ref_x = (x + px).min(reference.width - 1);
                    let ref_y = (y + py).min(reference.height - 1);
                    prediction[(py * size + px) as usize] = reference.get_y(ref_x, ref_y) as i16;
                }
            }
        }
        _ => {
            // Motion compensation with sub-pixel interpolation
            for py in 0..size {
                for px in 0..size {
                    let ref_x = src_x + px as f64;
                    let ref_y = src_y + py as f64;

                    // Bilinear interpolation for sub-pixel precision
                    let x0 = ref_x.floor() as u32;
                    let y0 = ref_y.floor() as u32;
                    let x1 = (x0 + 1).min(reference.width - 1);
                    let y1 = (y0 + 1).min(reference.height - 1);

                    let dx = ref_x - ref_x.floor();
                    let dy = ref_y - ref_y.floor();

                    let p00 = reference.get_y(x0, y0) as f64;
                    let p10 = reference.get_y(x1, y0) as f64;
                    let p01 = reference.get_y(x0, y1) as f64;
                    let p11 = reference.get_y(x1, y1) as f64;

                    let interp = (1.0 - dx) * (1.0 - dy) * p00
                        + dx * (1.0 - dy) * p10
                        + (1.0 - dx) * dy * p01
                        + dx * dy * p11;

                    prediction[(py * size + px) as usize] = interp.round() as i16;
                }
            }
        }
    }

    prediction
}

/// Apply compound prediction (average of two references).
pub fn predict_compound(
    mv1: &MotionVector,
    mv2: &MotionVector,
    x: u32,
    y: u32,
    size: u32,
    reference1: &crate::Frame,
    reference2: &crate::Frame,
) -> Vec<i16> {
    let pred1 = predict_inter(InterMode::NewMv, mv1, x, y, size, reference1);
    let pred2 = predict_inter(InterMode::NewMv, mv2, x, y, size, reference2);

    // Average the two predictions
    pred1.iter()
        .zip(pred2.iter())
        .map(|(p1, p2)| (p1 + p2 + 1) / 2) // Round to nearest
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inter_mode_compound() {
        assert!(InterMode::Compound.is_compound());
        assert!(InterMode::CompoundWarped.is_compound());
        assert!(!InterMode::NewMv.is_compound());
        assert!(!InterMode::ZeroMv.is_compound());
    }
}
