//! Intra prediction for H.264.
//!
//! Implements intra frame prediction modes for I-frames.

use super::macroblock::{I16x16PredMode, I4x4PredMode, ChromaPredMode};

/// Intra predictor for H.264.
pub struct IntraPredictor;

impl IntraPredictor {
    /// Predict 16x16 luma block.
    pub fn predict_16x16(
        dst: &mut [u8],
        dst_stride: u32,
        width: u32,
        height: u32,
        mode: I16x16PredMode,
        above: &[u8],
        left: &[u8],
    ) {
        match mode {
            I16x16PredMode::Vertical => {
                for y in 0..height {
                    for x in 0..width {
                        dst[(y * dst_stride + x) as usize] = above[x as usize];
                    }
                }
            }
            I16x16PredMode::Horizontal => {
                for y in 0..height {
                    for x in 0..width {
                        dst[(y * dst_stride + x) as usize] = left[y as usize];
                    }
                }
            }
            I16x16PredMode::Dc => {
                // Calculate DC value from above and left
                let mut sum = 0u32;
                for &v in above.iter().take(width as usize) {
                    sum += v as u32;
                }
                for &v in left.iter().take(height as usize) {
                    sum += v as u32;
                }
                let count = (width + height) as u32;
                let dc = (sum / count.max(1)) as u8;

                for y in 0..height {
                    for x in 0..width {
                        dst[(y * dst_stride + x) as usize] = dc;
                    }
                }
            }
            I16x16PredMode::Plane => {
                // Plane prediction (more complex)
                for y in 0..height {
                    for x in 0..width {
                        let x = x as i32;
                        let y = y as i32;
                        let w = width as i32;
                        let h = height as i32;

                        // Calculate plane prediction
                        let h_grad = Self::calc_h_grad(above, w);
                        let v_grad = Self::calc_v_grad(left, h);

                        let a = 16 * (above[w as usize - 1] as i32 + left[h as usize - 1] as i32);
                        let b = Self::calc_b(h, v_grad);
                        let c = Self::calc_c(w, h_grad);
                        let pred = (a + b * (y * 2 - h + 1) + c * (x * 2 - w + 1) + 32) >> 6;

                        dst[(y as u32 * dst_stride + x as u32) as usize] =
                            pred.clamp(0, 255) as u8;
                    }
                }
            }
        }
    }

    /// Predict 4x4 luma block.
    pub fn predict_4x4(
        dst: &mut [u8],
        dst_stride: u32,
        mode: I4x4PredMode,
        above: &[u8],
        left: &[u8],
        above_left: u8,
    ) {
        match mode {
            I4x4PredMode::Vertical => {
                for y in 0..4 {
                    for x in 0..4 {
                        dst[(y * dst_stride + x) as usize] = above[x as usize];
                    }
                }
            }
            I4x4PredMode::Horizontal => {
                for y in 0..4 {
                    for x in 0..4 {
                        dst[(y * dst_stride + x) as usize] = left[y as usize];
                    }
                }
            }
            I4x4PredMode::Dc => {
                let dc = if above.len() >= 4 && left.len() >= 4 {
                    let mut sum = 0u32;
                    for v in above.iter().take(4) {
                        sum += *v as u32;
                    }
                    for v in left.iter().take(4) {
                        sum += *v as u32;
                    }
                    (sum / 8) as u8
                } else {
                    128
                };

                for y in 0..4 {
                    for x in 0..4 {
                        dst[(y * dst_stride + x) as usize] = dc;
                    }
                }
            }
            I4x4PredMode::DiagonalDownLeft => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = x + y;
                        dst[(y * dst_stride + x) as usize] =
                            if idx < 8 { above[idx as usize + 1] } else { above[7] };
                    }
                }
            }
            I4x4PredMode::DiagonalDownRight => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = x as i32 - y as i32;
                        dst[(y * dst_stride + x) as usize] = if idx == 0 {
                            above_left
                        } else if idx > 0 {
                            above[idx as usize - 1]
                        } else {
                            left[-idx as usize - 1]
                        };
                    }
                }
            }
            I4x4PredMode::VerticalRight => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = (y as i32 * 2 + x as i32) / 2;
                        dst[(y * dst_stride + x) as usize] = if idx == 0 {
                            above_left
                        } else if idx > 0 {
                            above[idx as usize - 1]
                        } else {
                            left[0]
                        };
                    }
                }
            }
            I4x4PredMode::HorizontalDown => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = (x as i32 * 2 + y as i32) / 2;
                        dst[(y * dst_stride + x) as usize] = if idx == 0 {
                            above_left
                        } else if idx > 0 {
                            left[idx as usize - 1]
                        } else {
                            above[0]
                        };
                    }
                }
            }
            I4x4PredMode::VerticalLeft => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = (x as i32 + y as i32 * 2) / 2;
                        dst[(y * dst_stride + x) as usize] =
                            if idx < 8 { above[idx as usize + 1] } else { above[7] };
                    }
                }
            }
            I4x4PredMode::HorizontalUp => {
                for y in 0..4 {
                    for x in 0..4 {
                        let idx = (x as i32 * 2 + y as i32) / 2;
                        dst[(y * dst_stride + x) as usize] =
                            if idx < 8 { left[idx as usize] } else { left[7] };
                    }
                }
            }
        }
    }

    /// Predict 8x8 chroma block.
    pub fn predict_chroma_8x8(
        dst: &mut [u8],
        dst_stride: u32,
        mode: ChromaPredMode,
        above: &[u8],
        left: &[u8],
    ) {
        match mode {
            ChromaPredMode::Vertical => {
                for y in 0..8 {
                    for x in 0..8 {
                        dst[(y * dst_stride + x) as usize] = above[x as usize];
                    }
                }
            }
            ChromaPredMode::Horizontal => {
                for y in 0..8 {
                    for x in 0..8 {
                        dst[(y * dst_stride + x) as usize] = left[y as usize];
                    }
                }
            }
            ChromaPredMode::Dc => {
                let mut sum = 0u32;
                for v in above.iter().take(8) {
                    sum += *v as u32;
                }
                for v in left.iter().take(8) {
                    sum += *v as u32;
                }
                let dc = (sum / 16) as u8;

                for y in 0..8 {
                    for x in 0..8 {
                        dst[(y * dst_stride + x) as usize] = dc;
                    }
                }
            }
            ChromaPredMode::Plane => {
                for y in 0..8 {
                    for x in 0..8 {
                        let x = x as i32;
                        let y = y as i32;

                        let h_grad = Self::calc_h_grad(above, 8);
                        let v_grad = Self::calc_v_grad(left, 8);

                        let a = 16 * (above[7] as i32 + left[7] as i32);
                        let b = Self::calc_b(8, v_grad);
                        let c = Self::calc_c(8, h_grad);
                        let pred = (a + b * (y * 2 - 8 + 1) + c * (x * 2 - 8 + 1) + 32) >> 6;

                        dst[(y as u32 * dst_stride + x as u32) as usize] =
                            pred.clamp(0, 255) as u8;
                    }
                }
            }
        }
    }

    /// Calculate horizontal gradient for plane prediction.
    fn calc_h_grad(above: &[u8], width: i32) -> i32 {
        let mut sum = 0i32;
        for i in 0..width - 1 {
            sum += (i + 1) * (above[(i + 1) as usize] as i32 - above[i as usize] as i32);
        }
        sum
    }

    /// Calculate vertical gradient for plane prediction.
    fn calc_v_grad(left: &[u8], height: i32) -> i32 {
        let mut sum = 0i32;
        for i in 0..height - 1 {
            sum += (i + 1) * (left[(i + 1) as usize] as i32 - left[i as usize] as i32);
        }
        sum
    }

    /// Calculate B coefficient for plane prediction.
    fn calc_b(height: i32, v_grad: i32) -> i32 {
        (5 * v_grad + 32) >> 6
    }

    /// Calculate C coefficient for plane prediction.
    fn calc_c(width: i32, h_grad: i32) -> i32 {
        (5 * h_grad + 32) >> 6
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predict_4x4_vertical() {
        let mut dst = [0u8; 16];
        let above = [16u8, 32, 48, 64, 80, 96, 112, 128];
        let left = [8u8, 24, 40, 56];

        IntraPredictor::predict_4x4(&mut dst, 4, I4x4PredMode::Vertical, &above, &left, 128);

        // Check first row
        assert_eq!(dst[0], 16);
        assert_eq!(dst[1], 32);
        assert_eq!(dst[2], 48);
        assert_eq!(dst[3], 64);
    }

    #[test]
    fn test_predict_4x4_horizontal() {
        let mut dst = [0u8; 16];
        let above = [16u8, 32, 48, 64, 80, 96, 112, 128];
        let left = [8u8, 24, 40, 56];

        IntraPredictor::predict_4x4(&mut dst, 4, I4x4PredMode::Horizontal, &above, &left, 128);

        // Check first column
        assert_eq!(dst[0], 8);
        assert_eq!(dst[4], 24);
        assert_eq!(dst[8], 40);
        assert_eq!(dst[12], 56);
    }

    #[test]
    fn test_predict_chroma_dc() {
        let mut dst = [0u8; 64];
        let above = [128u8; 8];
        let left = [128u8; 8];

        IntraPredictor::predict_chroma_8x8(
            &mut dst,
            8,
            ChromaPredMode::Dc,
            &above,
            &left,
        );

        // All should be DC value (128)
        for &v in dst.iter() {
            assert_eq!(v, 128);
        }
    }
}
