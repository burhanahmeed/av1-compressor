//! Intra prediction (71 modes).

/// Intra prediction modes in AV1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IntraMode {
    /// DC prediction (average of boundary pixels).
    DC,

    /// Vertical prediction.
    V,

    /// Horizontal prediction.
    H,

    /// Smooth prediction.
    Smooth,

    /// Smooth vertical prediction.
    SmoothV,

    /// Smooth horizontal prediction.
    SmoothH,

    /// Paeth predictor (based on gradients).
    Paeth,

    /// Directional prediction (0-63 angles).
    Directional(u8),

    /// Chroma from luma (CfL).
    ChromaFromLuma,
}

impl IntraMode {
    /// Get the total number of intra modes.
    pub fn count() -> u8 {
        71
    }

    /// Check if this is a directional mode.
    pub fn is_directional(self) -> bool {
        matches!(self, IntraMode::Directional(_))
    }

    /// Get the angle for directional modes.
    pub fn angle(self) -> Option<u8> {
        match self {
            IntraMode::Directional(angle) => Some(angle),
            _ => None,
        }
    }

    /// Convert from a raw mode number (0-70).
    pub fn from_raw(raw: u8) -> Self {
        match raw {
            0 => IntraMode::DC,
            1 => IntraMode::V,
            2 => IntraMode::H,
            3 => IntraMode::Smooth,
            4 => IntraMode::SmoothV,
            5 => IntraMode::SmoothH,
            6 => IntraMode::Paeth,
            7..=70 => IntraMode::Directional(raw - 7),
            _ => IntraMode::DC,
        }
    }

    /// Convert to a raw mode number (0-70).
    pub fn to_raw(self) -> u8 {
        match self {
            IntraMode::DC => 0,
            IntraMode::V => 1,
            IntraMode::H => 2,
            IntraMode::Smooth => 3,
            IntraMode::SmoothV => 4,
            IntraMode::SmoothH => 5,
            IntraMode::Paeth => 6,
            IntraMode::Directional(angle) => 7 + angle,
            IntraMode::ChromaFromLuma => 0, // CfL uses luma mode
        }
    }
}

/// Apply intra prediction to a block.
///
/// # Parameters
/// - `mode`: Intra prediction mode to use
/// - `x`: Block X coordinate (pixels)
/// - `y`: Block Y coordinate (pixels)
/// - `size`: Block size (pixels)
/// - `frame`: Input frame
///
/// # Returns
/// Predicted pixel values for the block.
pub fn predict_intra(
    mode: IntraMode,
    x: u32,
    y: u32,
    size: u32,
    frame: &crate::Frame,
) -> Vec<i16> {
    // Get boundary pixels
    let above = get_above_pixels(x, y, size, frame);
    let left = get_left_pixels(x, y, size, frame);

    let mut prediction = vec![0i16; (size * size) as usize];

    match mode {
        IntraMode::DC => {
            let dc_value = calculate_dc(&above, &left);
            for p in prediction.iter_mut() {
                *p = dc_value;
            }
        }
        IntraMode::V => {
            for py in 0..size {
                for px in 0..size {
                    prediction[(py * size + px) as usize] = above[px as usize] as i16;
                }
            }
        }
        IntraMode::H => {
            for py in 0..size {
                for px in 0..size {
                    prediction[(py * size + px) as usize] = left[py as usize] as i16;
                }
            }
        }
        IntraMode::Smooth => {
            for py in 0..size {
                for px in 0..size {
                    let pred = smooth_predict(px, py, size, &above, &left);
                    prediction[(py * size + px) as usize] = pred;
                }
            }
        }
        IntraMode::Directional(angle) => {
            directional_predict(&mut prediction, angle, x, y, size, frame);
        }
        _ => {
            // Default to DC for unimplemented modes
            let dc_value = calculate_dc(&above, &left);
            for p in prediction.iter_mut() {
                *p = dc_value;
            }
        }
    }

    prediction
}

/// Get pixels above the block.
fn get_above_pixels(x: u32, y: u32, size: u32, frame: &crate::Frame) -> Vec<u8> {
    let mut pixels = vec![128u8; (size + 1) as usize]; // Default to 128

    if y == 0 {
        return pixels; // Top of frame
    }

    let y_above = y - 1;
    let x_start = x.saturating_sub(1);

    for i in 0..=size {
        let px = (x_start + i).min(frame.width - 1);
        pixels[i as usize] = frame.get_y(px, y_above);
    }

    pixels
}

/// Get pixels to the left of the block.
fn get_left_pixels(x: u32, y: u32, size: u32, frame: &crate::Frame) -> Vec<u8> {
    let mut pixels = vec![128u8; (size + 1) as usize]; // Default to 128

    if x == 0 {
        return pixels; // Left edge of frame
    }

    let x_left = x - 1;
    let y_start = y.saturating_sub(1);

    for i in 0..=size {
        let py = (y_start + i).min(frame.height - 1);
        pixels[i as usize] = frame.get_y(x_left, py);
    }

    pixels
}

/// Calculate DC value (average of boundary pixels).
fn calculate_dc(above: &[u8], left: &[u8]) -> i16 {
    let mut sum: u32 = 0;
    let mut count = 0usize;

    for &p in above.iter().skip(1) {
        sum += p as u32;
        count += 1;
    }
    for &p in left.iter().skip(1) {
        sum += p as u32;
        count += 1;
    }

    if count == 0 {
        return 128;
    }

    (sum / count as u32) as i16
}

/// Smooth prediction (interpolates between boundaries).
fn smooth_predict(px: u32, py: u32, size: u32, above: &[u8], left: &[u8]) -> i16 {
    let top = above[(px + 1) as usize] as i32;
    let left_val = left[(py + 1) as usize] as i32;
    let top_left = above[0] as i32;

    // Weights based on position
    let wx = (px as i32 * 2 + 1) as f32 / (2.0 * size as f32);
    let wy = (py as i32 * 2 + 1) as f32 / (2.0 * size as f32);

    let pred = (1.0 - wx) * (1.0 - wy) * top_left as f32
        + wx * (1.0 - wy) * top as f32
        + (1.0 - wx) * wy * left_val as f32
        + wx * wy * ((top + left_val) / 2) as f32;

    pred.round() as i16
}

/// Directional prediction using angular interpolation.
fn directional_predict(
    prediction: &mut [i16],
    angle: u8,
    _x: u32,
    _y: u32,
    size: u32,
    _frame: &crate::Frame,
) {
    // Simplified directional prediction
    // A real implementation would use the angular modes from the AV1 spec

    // For now, fall back to a weighted average
    // Angle 0-31: more vertical, Angle 32-63: more horizontal
    let vertical_weight = if angle < 32 { 1.0 } else { 0.5 };
    let horizontal_weight = 1.0 - vertical_weight;

    for py in 0..size {
        for px in 0..size {
            let idx = (py * size + px) as usize;
            // Simple directional approximation
            prediction[idx] = ((128.0 * vertical_weight + 128.0 * horizontal_weight) as i16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intra_mode_conversion() {
        assert_eq!(IntraMode::DC.to_raw(), 0);
        assert_eq!(IntraMode::V.to_raw(), 1);
        assert_eq!(IntraMode::H.to_raw(), 2);
        assert_eq!(IntraMode::Directional(0).to_raw(), 7);
        assert_eq!(IntraMode::Directional(63).to_raw(), 70);
    }

    #[test]
    fn test_raw_to_intra_mode() {
        assert_eq!(IntraMode::from_raw(0), IntraMode::DC);
        assert_eq!(IntraMode::from_raw(1), IntraMode::V);
        assert_eq!(IntraMode::from_raw(7), IntraMode::Directional(0));
        assert_eq!(IntraMode::from_raw(70), IntraMode::Directional(63));
    }
}
