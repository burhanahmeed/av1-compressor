//! Motion estimation and motion vectors.

/// Motion vector with sub-pixel precision (1/8 pixel).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionVector {
    /// Horizontal component (1/8 pixel units).
    pub x: i16,

    /// Vertical component (1/8 pixel units).
    pub y: i16,

    /// Reference frame index.
    pub ref_frame: ReferenceFrame,
}

impl MotionVector {
    /// Create a new motion vector.
    pub fn new(x: i16, y: i16, ref_frame: ReferenceFrame) -> Self {
        Self { x, y, ref_frame }
    }

    /// Create a zero motion vector.
    pub fn zero(ref_frame: ReferenceFrame) -> Self {
        Self { x: 0, y: 0, ref_frame }
    }

    /// Check if this is a zero motion vector.
    pub fn is_zero(&self) -> bool {
        self.x == 0 && self.y == 0
    }

    /// Get the magnitude of this motion vector.
    pub fn magnitude(&self) -> f64 {
        ((self.x as f64).powi(2) + (self.y as f64).powi(2)).sqrt()
    }

    /// Scale this motion vector.
    pub fn scale(&self, scale: f64) -> Self {
        Self {
            x: (self.x as f64 * scale).round() as i16,
            y: (self.y as f64 * scale).round() as i16,
            ref_frame: self.ref_frame,
        }
    }
}

/// Reference frame selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReferenceFrame {
    /// Intra frame (no reference).
    Intra,

    /// Last frame (most recent).
    Last,

    /// Last2 frame (second most recent).
    Last2,

    /// Last3 frame (third most recent).
    Last3,

    /// Golden frame (periodic keyframe).
    Golden,

    /// Alternate reference (future frame).
    AltRef,

    /// Alternate reference 2.
    AltRef2,
}

impl ReferenceFrame {
    /// Get the index of this reference frame.
    pub fn index(self) -> Option<usize> {
        match self {
            ReferenceFrame::Intra => None,
            ReferenceFrame::Last => Some(0),
            ReferenceFrame::Last2 => Some(1),
            ReferenceFrame::Last3 => Some(2),
            ReferenceFrame::Golden => Some(3),
            ReferenceFrame::AltRef => Some(4),
            ReferenceFrame::AltRef2 => Some(5),
        }
    }

    /// Check if this is a backward reference.
    pub fn is_backward(self) -> bool {
        matches!(
            self,
            ReferenceFrame::Last | ReferenceFrame::Last2 | ReferenceFrame::Last3 | ReferenceFrame::Golden
        )
    }

    /// Check if this is a forward (future) reference.
    pub fn is_forward(self) -> bool {
        matches!(self, ReferenceFrame::AltRef | ReferenceFrame::AltRef2)
    }
}

/// Motion estimation parameters.
#[derive(Clone, Copy, Debug)]
pub struct MotionEstimationParams {
    /// Search range in pixels.
    pub search_range: u8,

    /// Sub-pixel precision (1=full, 2=half, 4=quarter, 8=eighth).
    pub subpixel_precision: u8,

    /// Enable diamond search (faster).
    pub enable_diamond_search: bool,

    /// Enable global motion estimation.
    pub enable_global_motion: bool,
}

impl Default for MotionEstimationParams {
    fn default() -> Self {
        Self {
            search_range: 16,
            subpixel_precision: 8, // 1/8 pixel
            enable_diamond_search: true,
            enable_global_motion: false,
        }
    }
}

/// Motion estimation result.
#[derive(Clone, Debug)]
pub struct MotionEstimation {
    /// Best motion vector found.
    pub mv: MotionVector,

    /// Motion cost (rate-distortion).
    pub cost: f64,

    /// Prediction error (SAD/SATD).
    pub error: u64,
}

/// Perform motion estimation for a block.
///
/// # Parameters
/// - `block`: Block to find motion for
/// - `frame`: Current frame
/// - `reference`: Reference frame
/// - `params`: Motion estimation parameters
///
/// # Returns
/// Best motion vector and associated metrics.
pub fn estimate_motion(
    block_x: u32,
    block_y: u32,
    block_size: u32,
    frame: &crate::Frame,
    reference: &crate::Frame,
    params: &MotionEstimationParams,
) -> MotionEstimation {
    let best_mv = if params.enable_diamond_search {
        diamond_search(block_x, block_y, block_size, frame, reference, params.search_range)
    } else {
        full_search(block_x, block_y, block_size, frame, reference, params.search_range)
    };

    let error = calculate_sad(
        block_x,
        block_y,
        best_mv.x,
        best_mv.y,
        block_size,
        frame,
        reference,
    );

    MotionEstimation {
        mv: best_mv,
        cost: error as f64, // Simplified cost
        error,
    }
}

/// Full-pixel exhaustive search.
fn full_search(
    block_x: u32,
    block_y: u32,
    block_size: u32,
    frame: &crate::Frame,
    reference: &crate::Frame,
    range: u8,
) -> MotionVector {
    let mut best_mv = MotionVector::zero(ReferenceFrame::Last);
    let mut best_error = u64::MAX;

    let range = range as i16;

    for dy in -range..=range {
        for dx in -range..=range {
            let error = calculate_sad(
                block_x,
                block_y,
                dx * 8, // Convert to 1/8 pixel units
                dy * 8,
                block_size,
                frame,
                reference,
            );

            if error < best_error {
                best_error = error;
                best_mv = MotionVector::new(dx * 8, dy * 8, ReferenceFrame::Last);
            }
        }
    }

    best_mv
}

/// Diamond search (faster than full search).
fn diamond_search(
    block_x: u32,
    block_y: u32,
    block_size: u32,
    frame: &crate::Frame,
    reference: &crate::Frame,
    range: u8,
) -> MotionVector {
    let mut mv_x = 0i16;
    let mut mv_y = 0i16;
    let mut best_error = calculate_sad(block_x, block_y, 0, 0, block_size, frame, reference);

    let step = 4i16; // Initial step size
    let threshold = 1i16; // Stop when step is below this

    loop {
        let mut improved = false;

        // Diamond pattern points: (0,-step), (step,0), (0,step), (-step,0)
        let offsets = [(0, -step), (step, 0), (0, step), (-step, 0)];

        for (dx, dy) in offsets {
            let new_x = mv_x + dx * 8;
            let new_y = mv_y + dy * 8;

            // Check bounds
            if (block_x as i16 + new_x / 8) < 0
                || (block_y as i16 + new_y / 8) < 0
                || (block_x as i16 + new_x / 8) >= reference.width as i16
                || (block_y as i16 + new_y / 8) >= reference.height as i16
            {
                continue;
            }

            let error = calculate_sad(
                block_x,
                block_y,
                new_x,
                new_y,
                block_size,
                frame,
                reference,
            );

            if error < best_error {
                best_error = error;
                mv_x = new_x;
                mv_y = new_y;
                improved = true;
            }
        }

        if !improved {
            if step <= threshold {
                break;
            }
            // Reduce step size and continue
        }
    }

    MotionVector::new(mv_x, mv_y, ReferenceFrame::Last)
}

/// Calculate Sum of Absolute Differences (SAD).
fn calculate_sad(
    block_x: u32,
    block_y: u32,
    mv_x: i16, // 1/8 pixel units
    mv_y: i16, // 1/8 pixel units
    block_size: u32,
    frame: &crate::Frame,
    reference: &crate::Frame,
) -> u64 {
    // For simplicity, use full-pixel SAD
    let src_x = (block_x as i16 + mv_x / 8) as i32;
    let src_y = (block_y as i16 + mv_y / 8) as i32;

    let mut sad = 0u64;

    for dy in 0..block_size {
        for dx in 0..block_size {
            let ref_x = (src_x + dx as i32).clamp(0, reference.width as i32 - 1) as u32;
            let ref_y = (src_y + dy as i32).clamp(0, reference.height as i32 - 1) as u32;
            let cur_x = block_x + dx;
            let cur_y = block_y + dy;

            let diff = frame.get_y(cur_x, cur_y) as i16 - reference.get_y(ref_x, ref_y) as i16;
            sad += diff.abs() as u64;
        }
    }

    sad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_vector_zero() {
        let mv = MotionVector::zero(ReferenceFrame::Last);
        assert!(mv.is_zero());
    }

    #[test]
    fn test_motion_vector_magnitude() {
        let mv = MotionVector::new(8, 6, ReferenceFrame::Last); // 1 pixel right, 0.75 pixel down
        let mag = mv.magnitude();
        assert!((mag - 10.0).abs() < 0.1); // sqrt(64 + 36) = 10
    }

    #[test]
    fn test_reference_frame_index() {
        assert_eq!(ReferenceFrame::Last.index(), Some(0));
        assert_eq!(ReferenceFrame::Golden.index(), Some(3));
        assert_eq!(ReferenceFrame::Intra.index(), None);
    }

    #[test]
    fn test_reference_frame_direction() {
        assert!(ReferenceFrame::Last.is_backward());
        assert!(ReferenceFrame::AltRef.is_forward());
        assert!(!ReferenceFrame::Intra.is_backward());
    }
}
