//! Transform operations for H.264.
//!
//! Implements inverse quantization and inverse transform for residual data.

/// Transform operations for H.264.
pub struct Transform;

impl Transform {
    /// Inverse quantize 4x4 block.
    ///
    /// coeff: Quantized coefficient
    /// qP: Quantization parameter
    /// Returns: Dequantized coefficient
    #[inline]
    pub fn dequant_4x4(coeff: i32, qp: u8, scaling_list: Option<&[i32; 16]>) -> i32 {
        let q_bits = 15 + qp as u32 / 6;

        let scale_factor = if let Some(list) = scaling_list {
            list[0]
        } else {
            // Default scaling list (flat)
            16
        };

        let level = coeff * scale_factor;
        let q = (1 << (q_bits - 1)) as i32;

        ((level + q) >> q_bits).max(-1 << (17 - q_bits as i32)).min(1 << (17 - q_bits as i32))
    }

    /// Inverse quantize DC coefficient for 16x16 luma block.
    #[inline]
    pub fn dequant_luma_dc(coeff: i32, qp: u8) -> i32 {
        let q_bits = 15 + qp as u32 / 6;
        let scale = 16;

        // Special case for DC: use q_bits - 1
        let q = (1 << (q_bits - 1)) as i32;
        ((coeff * scale + q) >> (q_bits - 1)).max(1 << (17 - q_bits as i32))
    }

    /// Inverse quantize DC coefficient for chroma.
    #[inline]
    pub fn dequant_chroma_dc(coeff: i32, qp: u8) -> i32 {
        let q_bits = 15 + qp as u32 / 6;
        let scale = 16;

        let q = (1 << (q_bits - 1)) as i32;
        ((coeff * scale + q) >> (q_bits - 1))
    }

    /// Inverse transform 4x4 luma residual block.
    ///
    /// This is a simplified Hadamard transform for H.264.
    pub fn itransform_4x4(input: &[i32; 16]) -> [i32; 16] {
        let mut output = [0i32; 16];

        // Stage 1: Horizontal butterfly
        let mut s = [0i32; 16];
        for i in 0..4 {
            let i4 = i * 4;
            s[i4] = input[i4] + input[i4 + 2];
            s[i4 + 1] = input[i4 + 1] + input[i4 + 3];
            s[i4 + 2] = input[i4] - input[i4 + 2];
            s[i4 + 3] = input[i4 + 1] - input[i4 + 3];
        }

        // Stage 2: Vertical butterfly
        for i in 0..4 {
            output[i] = s[i] + s[i + 8];
            output[i + 4] = s[i + 4] + s[i + 12];
            output[i + 8] = s[i] - s[i + 8];
            output[i + 12] = s[i + 4] - s[i + 12];
        }

        // Stage 3: Horizontal butterfly on result
        let mut temp = [0i32; 16];
        for i in 0..4 {
            let i4 = i * 4;
            temp[i4] = output[i4] + output[i4 + 2];
            temp[i4 + 1] = output[i4 + 1] + output[i4 + 2] + output[i4 + 2] + output[i4 + 3];
            temp[i4 + 2] = output[i4] - output[i4 + 2] + output[i4 + 1] - output[i4 + 3];
            temp[i4 + 3] = output[i4 + 1] - output[i4 + 3];
        }

        // Stage 4: Vertical butterfly on result
        for i in 0..4 {
            output[i] = temp[i] + temp[i + 8];
            output[i + 4] = temp[i + 4] + temp[i + 12];
            output[i + 8] = temp[i] - temp[i + 8];
            output[i + 12] = temp[i + 4] - temp[i + 12];
        }

        output
    }

    /// Inverse Hadamard transform for 4x4 DC coefficients.
    pub fn ihadamard_4x4(input: &[i32; 16]) -> [i32; 16] {
        let mut output = [0i32; 16];

        // Stage 1: Butterfly
        for i in 0..4 {
            let i4 = i * 4;
            output[i4] = input[i4] + input[i4 + 2];
            output[i4 + 1] = input[i4 + 1] + input[i4 + 3];
            output[i4 + 2] = input[i4] - input[i4 + 2];
            output[i4 + 3] = input[i4 + 1] - input[i4 + 3];
        }

        // Stage 2: Butterfly
        for i in 0..4 {
            let s1 = output[i] + output[i + 8];
            let s2 = output[i + 4] + output[i + 12];
            let s3 = output[i] - output[i + 8];
            let s4 = output[i + 4] - output[i + 12];

            output[i] = s1 + s2;
            output[i + 4] = s1 - s2;
            output[i + 8] = s3 + s4;
            output[i + 12] = s3 - s4;
        }

        output
    }

    /// Add residual to prediction.
    pub fn add_residual_4x4(
        dst: &mut [u8],
        dst_stride: u32,
        residual: &[i32],
    ) {
        for y in 0..4 {
            for x in 0..4 {
                let idx = (y * dst_stride + x) as usize;
                let val: i32 = dst[idx] as i32 + residual[(y * 4 + x) as usize];
                dst[idx] = val.clamp(0, 255) as u8;
            }
        }
    }

    /// Add residual to 16x16 block.
    pub fn add_residual_16x16(
        dst: &mut [u8],
        dst_stride: u32,
        residual: &[i32],
    ) {
        for y in 0..16 {
            for x in 0..16 {
                let idx = (y * dst_stride + x) as usize;
                let val: i32 = dst[idx] as i32 + residual[(y * 16 + x) as usize];
                dst[idx] = val.clamp(0, 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dequant_4x4() {
        let coeff = 100;
        let qp = 26;
        let result = Transform::dequant_4x4(coeff, qp, None);
        // Should be approximately coeff * 16 >> 15
        assert!(result > 0);
    }

    #[test]
    fn test_ihadamard_4x4() {
        let input = [1i32; 16];
        let output = Transform::ihadamard_4x4(&input);
        // All ones should produce some output
        assert_ne!(output, [0i32; 16]);
    }

    #[test]
    fn test_add_residual() {
        let mut dst = [128u8; 16];
        let residual = [10i32; 16];
        Transform::add_residual_4x4(&mut dst, 4, &residual);

        // All values should be increased by 10 (clipped to 138)
        assert_eq!(dst[0], 138);
        assert_eq!(dst[15], 138);
    }

    #[test]
    fn test_add_residual_clipping() {
        let mut dst = [250u8; 16];
        let residual = [20i32; 16];
        Transform::add_residual_4x4(&mut dst, 4, &residual);

        // Should be clipped to 255
        assert_eq!(dst[0], 255);
    }
}
