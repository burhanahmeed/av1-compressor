//! H.264 Decoder implementation (Baseline Profile, I-frames only).

use super::{nal, sps, pps, slice, DecodedFrame, H264Error, H264Result};
use std::collections::HashMap;
use crate::Frame;

/// H.264 Decoder for Baseline Profile I-frames.
pub struct H264Decoder {
    /// Sequence parameter sets
    sps: HashMap<u32, sps::SeqParameterSet>,

    /// Picture parameter sets
    pps: HashMap<u32, pps::PicParameterSet>,

    /// Current SPS
    current_sps: Option<sps::SeqParameterSet>,

    /// Current PPS
    current_pps: Option<pps::PicParameterSet>,

    /// Frame number
    frame_num: u32,

    /// Last decoded frame
    last_frame: Option<DecodedFrame>,
}

impl H264Decoder {
    /// Create a new H.264 decoder.
    pub fn new() -> Self {
        Self {
            sps: HashMap::new(),
            pps: HashMap::new(),
            current_sps: None,
            current_pps: None,
            frame_num: 0,
            last_frame: None,
        }
    }

    /// Decode H.264 bitstream and return frames.
    ///
    /// For simplicity, this returns a single frame per call.
    pub fn decode(&mut self, data: &[u8]) -> H264Result<Vec<DecodedFrame>> {
        let mut frames = Vec::new();

        // Parse NAL units
        let nal_units = nal::NalUnit::parse_from_bitstream(data);

        for nal in &nal_units {
            match nal.header.nal_unit_type {
                nal::NalType::Sps => {
                    // Parse and store SPS
                    let sps = sps::SeqParameterSet::parse(&nal.data)?;
                    self.sps.insert(sps.sps_id, sps.clone());
                    self.current_sps = Some(sps);
                }
                nal::NalType::Pps => {
                    // Parse and store PPS
                    let pps = pps::PicParameterSet::parse(&nal.data)?;
                    self.pps.insert(pps.pps_id, pps.clone());
                    self.current_pps = Some(pps);
                }
                nal::NalType::IdrSlice | nal::NalType::Slice => {
                    // Decode slice
                    if let Some(frame) = self.decode_slice(nal)? {
                        frames.push(frame);
                    }
                }
                _ => {
                    // Ignore other NAL types for now
                }
            }
        }

        Ok(frames)
    }

    /// Decode a slice NAL unit.
    fn decode_slice(&mut self, nal: &nal::NalUnit) -> H264Result<Option<DecodedFrame>> {
        let sps = self.current_sps.as_ref()
            .ok_or(H264Error::MissingParameterSet("SPS"))?
            .clone();

        let pps = self.current_pps.as_ref()
            .ok_or(H264Error::MissingParameterSet("PPS"))?
            .clone();

        // Parse slice header
        let header = slice::SliceHeader::parse(&nal.data, &sps, &pps, nal.header.nal_unit_type)?;

        // Only support I-slices for now
        if !header.is_i_slice() {
            return Err(H264Error::UnsupportedFeature(
                "Only I-slices are supported".to_string(),
            ));
        }

        // Calculate frame dimensions
        let width = sps.width;
        let height = sps.height;

        // Create output frame
        let mut frame = DecodedFrame {
            width,
            height,
            y_plane: vec![128u8; (width * height) as usize],
            u_plane: vec![128u8; (width * height / 4) as usize],
            v_plane: vec![128u8; (width * height / 4) as usize],
            poc: self.frame_num as i32,
        };

        // Get slice QP
        let slice_qp = header.slice_qp(&pps);

        // Decode macroblocks
        // For MVP: just fill with a gradient pattern based on position
        self.decode_macroblocks_simple(&mut frame, &sps, slice_qp)?;

        self.frame_num = self.frame_num.wrapping_add(1);
        self.last_frame = Some(frame.clone());

        Ok(Some(frame))
    }

    /// Simple macroblock decoder (placeholder for full implementation).
    ///
    /// This creates a gradient pattern for visualization.
    fn decode_macroblocks_simple(
        &mut self,
        frame: &mut DecodedFrame,
        sps: &sps::SeqParameterSet,
        _qp: u8,
    ) -> H264Result<()> {
        let mb_width = sps.pic_width_in_mbs;
        let mb_height = sps.mb_rows();

        for mb_y in 0..mb_height {
            for mb_x in 0..mb_width {
                let base_x = mb_x * 16;
                let base_y = mb_y * 16;

                // Create a simple pattern for visualization
                for y in 0..16 {
                    for x in 0..16 {
                        let px = base_x + x;
                        let py = base_y + y;

                        if px < frame.width && py < frame.height {
                            // Gradient pattern
                            let value = ((px + py) / 4) as u8;
                            frame.set_y(px, py, value);

                            // Chroma subsampling (4:2:0)
                            if x % 2 == 0 && y % 2 == 0 {
                                let cx = px / 2;
                                let cy = py / 2;
                                frame.set_u(cx, cy, 128);
                                frame.set_v(cx, cy, 128);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Get the last decoded frame as a Frame.
    pub fn get_last_frame(&self) -> Option<Frame> {
        self.last_frame.as_ref().map(|f| f.to_frame())
    }

    /// Get the current SPS dimensions.
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.current_sps.as_ref().map(|sps| (sps.width, sps.height))
    }
}

impl Default for H264Decoder {
    fn default() -> Self {
        Self::new()
    }
}

/// Decode H.264 data to Frame.
pub fn decode_h264_to_frame(data: &[u8]) -> H264Result<Frame> {
    let mut decoder = H264Decoder::new();
    let frames = decoder.decode(data)?;

    if let Some(frame) = frames.first() {
        Ok(frame.to_frame())
    } else {
        Ok(decoder.get_last_frame().ok_or(H264Error::Other(
            "No frame decoded".to_string(),
        ))?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decoder_creation() {
        let decoder = H264Decoder::new();
        assert!(decoder.dimensions().is_none());
    }

    #[test]
    fn test_decoder_default() {
        let decoder = H264Decoder::default();
        assert!(decoder.sps.is_empty());
        assert!(decoder.pps.is_empty());
    }
}
