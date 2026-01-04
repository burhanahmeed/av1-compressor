//! Identity transform (no transformation).

/// Apply identity transform to a residual block.
///
/// The identity transform is used when the residual is already sparse
/// (contains mostly zeros), and applying a DCT/ADST wouldn't help.
pub fn identity_transform(residual: &[i16], size: u32) -> Vec<i16> {
    // Identity transform just passes through the data
    // (with proper bit-depth adjustment)
    residual.to_vec()
}

/// Inverse identity transform (same as forward).
pub fn inverse_identity_transform(coefficients: &[i32], size: u32) -> Vec<i16> {
    let size = size as usize;
    assert_eq!(coefficients.len(), size * size);

    // Just cast back, clamping to valid range
    coefficients.iter().map(|&c| c.clamp(i16::MIN as i32, i16::MAX as i32) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity_transform_passthrough() {
        let input = vec![1i16, 2, 3, 4];
        let output = identity_transform(&input, 2);
        assert_eq!(output, input);
    }

    #[test]
    fn test_inverse_identity_transform() {
        let input = vec![1i32, 2, 3, 4];
        let output = inverse_identity_transform(&input, 2);
        assert_eq!(output, vec![1i16, 2, 3, 4]);
    }

    #[test]
    fn test_inverse_identity_clamping() {
        let input = vec![i16::MIN as i32 - 1, i16::MAX as i32 + 1, 0, 100];
        let output = inverse_identity_transform(&input, 2);
        assert_eq!(output[0], i16::MIN);
        assert_eq!(output[1], i16::MAX);
        assert_eq!(output[2], 0);
        assert_eq!(output[3], 100);
    }
}
