//! Frame segmentation for quantization.

use crate::Frame;

/// Parameters for frame segmentation.
#[derive(Clone, Debug)]
pub struct SegmentationParams {
    /// Number of segments (1-8).
    pub num_segments: u8,

    /// Enable temporal update of segments.
    pub temporal_update: bool,

    /// Enable spatial prediction of segment map.
    pub spatial_prediction: bool,
}

impl Default for SegmentationParams {
    fn default() -> Self {
        Self {
            num_segments: 4,
            temporal_update: true,
            spatial_prediction: true,
        }
    }
}

/// A segmentation segment.
#[derive(Clone, Debug)]
pub struct Segment {
    /// Segment ID.
    pub id: u8,

    /// Quantizer index delta for this segment.
    pub q_delta: i8,

    /// Loop filter strength delta for this segment.
    pub lf_delta: i8,

    /// Reference frame for this segment (optional).
    pub reference_frame: Option<u8>,
}

impl Segment {
    /// Create a new segment.
    pub fn new(id: u8) -> Self {
        Self {
            id,
            q_delta: 0,
            lf_delta: 0,
            reference_frame: None,
        }
    }

    /// Get the actual Q index for this segment.
    pub fn q_index(&self, base_q: u8) -> u8 {
        (base_q as i16 + self.q_delta as i16).clamp(0, 255) as u8
    }
}

/// Segment map for a frame.
#[derive(Clone)]
pub struct SegmentMap {
    /// Segments for this frame.
    pub segments: Vec<Segment>,

    /// Map from superblock index to segment ID.
    pub map: Vec<u8>,
}

impl SegmentMap {
    /// Create a new segment map.
    pub fn new(num_segments: u8, num_superblocks: usize) -> Self {
        let segments = (0..num_segments).map(Segment::new).collect();
        let map = vec![0; num_superblocks];
        Self { segments, map }
    }

    /// Get the segment for a superblock.
    pub fn get_segment(&self, sb_idx: usize) -> Option<&Segment> {
        let seg_id = self.map.get(sb_idx)?;
        self.segments.get(*seg_id as usize)
    }

    /// Set the segment for a superblock.
    pub fn set_segment(&mut self, sb_idx: usize, seg_id: u8) {
        if sb_idx < self.map.len() && (seg_id as usize) < self.segments.len() {
            self.map[sb_idx] = seg_id;
        }
    }
}

/// Perform frame segmentation.
///
/// Divides the frame into segments based on content characteristics
/// (e.g., foreground vs background, textured vs smooth areas).
pub fn segment_frame(
    frame: &Frame,
    params: &SegmentationParams,
) -> SegmentMap {
    let sb_cols = frame.width.div_ceil(128);
    let sb_rows = frame.height.div_ceil(128);
    let num_sbs = (sb_cols * sb_rows) as usize;

    let mut seg_map = SegmentMap::new(params.num_segments, num_sbs);

    // Simple segmentation based on luma value
    // A real implementation would use more sophisticated clustering
    for sb_y in 0..sb_rows {
        for sb_x in 0..sb_cols {
            let sb_idx = (sb_y * sb_cols + sb_x) as usize;

            // Calculate average luma for this superblock
            let avg_luma = calculate_superblock_luma(sb_x, sb_y, frame);

            // Assign segment based on luma
            let seg_id = if params.num_segments >= 4 {
                // 4 segments based on quartiles
                if avg_luma < 64 {
                    0
                } else if avg_luma < 128 {
                    1
                } else if avg_luma < 192 {
                    2
                } else {
                    3
                }
            } else {
                // 2 segments: dark vs bright
                if avg_luma < 128 { 0 } else { 1 }
            };

            seg_map.set_segment(sb_idx, seg_id);
        }
    }

    // Set Q deltas for segments
    if let Some(seg) = seg_map.segments.get_mut(0) {
        seg.q_delta = -10; // Dark areas: more bits
    }
    if let Some(seg) = seg_map.segments.get_mut(1) {
        seg.q_delta = 5; // Mid tones: fewer bits
    }
    if params.num_segments >= 4 {
        if let Some(seg) = seg_map.segments.get_mut(2) {
            seg.q_delta = 10; // Bright mid: even fewer bits
        }
        if let Some(seg) = seg_map.segments.get_mut(3) {
            seg.q_delta = -5; // Very bright: more bits
        }
    }

    seg_map
}

/// Calculate average luma value for a superblock.
fn calculate_superblock_luma(sb_x: u32, sb_y: u32, frame: &Frame) -> u8 {
    let x = sb_x * 128;
    let y = sb_y * 128;

    let x_end = (x + 128).min(frame.width);
    let y_end = (y + 128).min(frame.height);

    let mut sum = 0u64;
    let mut count = 0u64;

    for py in y..y_end {
        for px in x..x_end {
            sum += frame.get_y(px, py) as u64;
            count += 1;
        }
    }

    if count == 0 {
        return 128;
    }

    (sum / count) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_segment_map() {
        let mut seg_map = SegmentMap::new(4, 10);
        assert_eq!(seg_map.segments.len(), 4);
        assert_eq!(seg_map.map.len(), 10);

        seg_map.set_segment(5, 2);
        assert_eq!(seg_map.map[5], 2);

        let seg = seg_map.get_segment(5);
        assert_eq!(seg.map(|s| s.id), Some(2));
    }

    #[test]
    fn test_segment_q_index() {
        let mut seg = Segment::new(0);
        seg.q_delta = -10;
        assert_eq!(seg.q_index(100), 90);
        assert_eq!(seg.q_index(10), 0); // Clamped
    }

    #[test]
    fn test_segmentation_params_default() {
        let params = SegmentationParams::default();
        assert_eq!(params.num_segments, 4);
        assert!(params.temporal_update);
    }
}
