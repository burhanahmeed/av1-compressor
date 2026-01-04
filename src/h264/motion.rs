//! Motion compensation for H.264 P-frames.
//!
//! Handles motion vector parsing and sample interpolation from reference frames.

use super::H264Result;

/// Motion vector.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionVector {
    /// Horizontal component (in 1/4 pixel units)
    pub x: i32,

    /// Vertical component (in 1/4 pixel units)
    pub y: i32,
}

impl MotionVector {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Reference frame list.
#[derive(Clone, Debug)]
pub struct ReferenceFrames {
    /// Decoded picture buffer (up to 16 reference frames)
    frames: Vec<Option<super::DecodedFrame>>,

    /// Current frame number
    frame_num: u32,

    /// Maximum number of reference frames
    max_ref_frames: usize,
}

impl ReferenceFrames {
    pub fn new(max_ref_frames: usize) -> Self {
        Self {
            frames: vec![None; max_ref_frames],
            frame_num: 0,
            max_ref_frames,
        }
    }

    /// Add a decoded frame to the reference list.
    pub fn add_frame(&mut self, frame: super::DecodedFrame) {
        // Simple sliding window - wrap around
        let idx = (self.frame_num as usize) % self.max_ref_frames;
        self.frames[idx] = Some(frame);
        self.frame_num = self.frame_num.wrapping_add(1);
    }

    /// Get a reference frame by frame number.
    pub fn get_frame(&self, frame_num: u32) -> Option<&super::DecodedFrame> {
        let idx = (frame_num as usize) % self.max_ref_frames;
        self.frames[idx].as_ref()
    }

    /// Get the most recent reference frame.
    pub fn get_latest(&self) -> Option<&super::DecodedFrame> {
        if self.frame_num == 0 {
            return None;
        }
        self.get_frame(self.frame_num.wrapping_sub(1))
    }
}

/// Motion compensation for interpolating reference samples.
pub struct MotionCompensation;

impl MotionCompensation {
    /// Fetch a luma sample from reference frame with quarter-pel precision.
    pub fn fetch_luma(
        ref_frame: &super::DecodedFrame,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> i16 {
        // Clamp to frame boundaries
        let x = x.clamp(0, (width - 1) as i32) as u32;
        let y = y.clamp(0, (height - 1) as i32) as u32;

        ref_frame.get_y(x, y) as i16
    }

    /// Fetch a chroma sample from reference frame with eighth-pel precision.
    pub fn fetch_chroma(
        ref_frame: &super::DecodedFrame,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        is_u: bool,
    ) -> i16 {
        // Chroma is half resolution
        let cw = width / 2;
        let ch = height / 2;

        let x = x.clamp(0, (cw - 1) as i32) as u32;
        let y = y.clamp(0, (ch - 1) as i32) as u32;

        if is_u {
            ref_frame.get_u(x, y) as i16
        } else {
            ref_frame.get_v(x, y) as i16
        }
    }

    /// Interpolate 4x4 luma block with quarter-pel motion vector.
    pub fn interpolate_luma_4x4(
        ref_frame: &super::DecodedFrame,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        mv: MotionVector,
    ) -> [i16; 16] {
        let mut result = [0i16; 16];

        // For MVP: ignore fractional MV precision
        // In real H.264, we'd need 6-tap filter for half-pel and bilinear for quarter-pel
        let x_offset = (mv.x / 4) as i32;
        let y_offset = (mv.y / 4) as i32;

        for y in 0..4i32 {
            for x in 0..4i32 {
                let src_x = src_x + x_offset + x;
                let src_y = src_y + y_offset + y;

                result[(y * 4 + x) as usize] = Self::fetch_luma(
                    ref_frame,
                    src_x,
                    src_y,
                    width,
                    height,
                );
            }
        }

        result
    }

    /// Interpolate chroma block with motion vector.
    pub fn interpolate_chroma_block(
        ref_frame: &super::DecodedFrame,
        src_x: i32,
        src_y: i32,
        width: u32,
        height: u32,
        mv: MotionVector,
        block_width: usize,
        block_height: usize,
        is_u: bool,
    ) -> Vec<i16> {
        let mut result = vec![0i16; block_width * block_height];

        // Chroma MV is 1/8 pixel, for MVP we ignore fractional precision
        let x_offset = (mv.x / 8) as i32;
        let y_offset = (mv.y / 8) as i32;

        for y in 0..block_height as i32 {
            for x in 0..block_width as i32 {
                let src_x = src_x + x_offset + x;
                let src_y = src_y + y_offset + y;

                result[(y * block_width as i32 + x) as usize] = Self::fetch_chroma(
                    ref_frame,
                    src_x,
                    src_y,
                    width,
                    height,
                    is_u,
                );
            }
        }

        result
    }

    /// Apply motion compensation to a macroblock.
    pub fn compensate_macroblock(
        ref_frame: &super::DecodedFrame,
        mb_x: u32,
        mb_y: u32,
        mv: MotionVector,
        width: u32,
        height: u32,
        luma_pred: &mut [i16; 256],
        chroma_pred: &mut [i16; 64],
        chroma_pred2: &mut [i16; 64],
    ) {
        let mb_origin_x = (mb_x * 16) as i32;
        let mb_origin_y = (mb_y * 16) as i32;

        // Compensate luma (16x16)
        for y in 0..16 {
            for x in 0..16 {
                let src_x = mb_origin_x + mv.x / 4 + x;
                let src_y = mb_origin_y + mv.y / 4 + y;

                luma_pred[(y * 16 + x) as usize] = Self::fetch_luma(
                    ref_frame,
                    src_x,
                    src_y,
                    width,
                    height,
                );
            }
        }

        // Compensate chroma (8x8 for each U/V)
        let chroma_x = (mb_x * 8) as i32;
        let chroma_y = (mb_y * 8) as i32;

        for y in 0..8 {
            for x in 0..8 {
                let src_x = chroma_x + mv.x / 8 + x;
                let src_y = chroma_y + mv.y / 8 + y;

                chroma_pred[(y * 8 + x) as usize] = Self::fetch_chroma(
                    ref_frame,
                    src_x,
                    src_y,
                    width,
                    height,
                    true, // U
                );

                chroma_pred2[(y * 8 + x) as usize] = Self::fetch_chroma(
                    ref_frame,
                    src_x,
                    src_y,
                    width,
                    height,
                    false, // V
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_motion_vector() {
        let mv = MotionVector::new(4, -2);
        assert_eq!(mv.x, 4);
        assert_eq!(mv.y, -2);
    }

    #[test]
    fn test_reference_frames() {
        let mut refs = ReferenceFrames::new(4);

        let frame = crate::h264::DecodedFrame {
            width: 320,
            height: 240,
            y_plane: vec![128u8; 320 * 240],
            u_plane: vec![128u8; 320 * 240 / 4],
            v_plane: vec![128u8; 320 * 240 / 4],
            poc: 0,
        };

        refs.add_frame(frame);
        assert!(refs.get_latest().is_some());
    }
}
