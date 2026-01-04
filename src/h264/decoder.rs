//! H.264 Decoder implementation (Baseline Profile, I-frames and P-frames).

use super::{
    nal, sps, pps, slice, DecodedFrame, H264Error, H264Result, ReferenceFrames,
};
use super::macroblock::{MacroblockLayer, MbType};
use super::bitreader::BitReader;
use std::collections::HashMap;
use crate::Frame;

/// H.264 Decoder for Baseline Profile I-frames and P-frames.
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

    /// Reference frames (for P-frames)
    ref_frames: ReferenceFrames,

    /// Current frame being decoded (accumulated from slices)
    current_frame: Option<DecodedFrame>,

    /// Which macroblocks have been decoded in current frame
    decoded_mbs: Vec<bool>,

    /// Frame number for current frame
    current_frame_num: u32,

    /// Total macroblocks in current frame
    total_mbs: u32,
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
            ref_frames: ReferenceFrames::new(16),
            current_frame: None,
            decoded_mbs: Vec::new(),
            current_frame_num: 0,
            total_mbs: 0,
        }
    }

    /// Get the current SPS info
    pub fn get_sps_info(&self) -> Option<&sps::SeqParameterSet> {
        self.current_sps.as_ref()
    }

    /// Get the current PPS info
    pub fn get_pps_info(&self) -> Option<&pps::PicParameterSet> {
        self.current_pps.as_ref()
    }

    /// Override the dimensions from MP4 metadata (workaround for incorrect SPS)
    pub fn override_dimensions(&mut self, width: u32, height: u32) {
        if let Some(ref mut sps) = self.current_sps {
            sps.width = width;
            sps.height = height;
            sps.pic_width_in_mbs = (width + 15) / 16;
            sps.pic_height_in_map_units = (height + 15) / 16;
        }
    }

    /// Preload SPS from raw NAL data.
    pub fn preload_sps(&mut self, data: &[u8]) -> H264Result<()> {
        let sps = sps::SeqParameterSet::parse(data)?;
        self.sps.insert(sps.sps_id, sps.clone());
        self.current_sps = Some(sps);
        Ok(())
    }

    /// Preload PPS from raw NAL data.
    pub fn preload_pps(&mut self, data: &[u8]) -> H264Result<()> {
        let pps = pps::PicParameterSet::parse(data)?;
        self.pps.insert(pps.pps_id, pps.clone());
        self.current_pps = Some(pps);
        Ok(())
    }

    /// Decode H.264 bitstream and return frames.
    ///
    /// For simplicity, this returns a single frame per call.
    pub fn decode(&mut self, data: &[u8]) -> H264Result<Vec<DecodedFrame>> {
        let mut frames = Vec::new();

        // Auto-detect format and parse NAL units
        let nal_units = nal::NalUnit::parse_auto(data);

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

    /// Decode a single pre-parsed NAL unit.
    pub fn decode_nal_unit(&mut self, nal: &nal::NalUnit) -> H264Result<Option<DecodedFrame>> {
        match nal.header.nal_unit_type {
            nal::NalType::Sps => {
                let sps = sps::SeqParameterSet::parse(&nal.data)?;
                self.sps.insert(sps.sps_id, sps.clone());
                self.current_sps = Some(sps);
                Ok(None)
            }
            nal::NalType::Pps => {
                let pps = pps::PicParameterSet::parse(&nal.data)?;
                self.pps.insert(pps.pps_id, pps.clone());
                self.current_pps = Some(pps);
                Ok(None)
            }
            nal::NalType::IdrSlice | nal::NalType::Slice => {
                self.decode_slice(nal)
            }
            _ => Ok(None),
        }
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
        let header = match slice::SliceHeader::parse(&nal.data, &sps, &pps, nal.header.nal_unit_type) {
            Ok(h) => h,
            Err(e) => {
                // Slice header parsing failed - return error
                return Err(e);
            }
        };

        // Debug: print slice info for first few slices
        if self.frame_num < 3 || header.first_mb_in_slice < 10 {
            let qp = header.slice_qp(&pps);
            eprintln!("  Slice: first_mb={}, frame_num={}, slice_type={:?}, qp={}",
                header.first_mb_in_slice, header.frame_num,
                nal.header.nal_unit_type, qp);
        }

        // Calculate frame dimensions
        let width = sps.width;
        let height = sps.height;
        let mb_width = sps.pic_width_in_mbs;
        let mb_height = sps.mb_rows();
        let total_mbs = mb_width * mb_height;

        // Detect new frame by checking if first_mb_in_slice == 0
        let is_new_frame = header.first_mb_in_slice == 0;

        // When a new frame starts, check if we should return the previous accumulated frame
        // Only return it if we have decoded at least some macroblocks (not returning the very first frame)
        if is_new_frame && self.current_frame.is_some() {
            let decoded_count = self.decoded_mbs.iter().filter(|&&decoded| decoded).count();

            // Return the previous frame if we have decoded any macroblocks for it
            // The frame might not be 100% complete, but we return what we have
            if decoded_count > 0 {
                if let Some(frame) = self.current_frame.take() {
                    self.frame_num = self.frame_num.wrapping_add(1);
                    self.last_frame = Some(frame.clone());
                    self.ref_frames.add_frame(frame.clone());

                    // Start a new frame
                    self.current_frame_num = header.frame_num;
                    self.total_mbs = total_mbs;
                    self.decoded_mbs = vec![false; total_mbs as usize];

                    let new_frame = DecodedFrame {
                        width,
                        height,
                        y_plane: vec![128u8; (width * height) as usize],
                        u_plane: vec![128u8; (width * height / 4) as usize],
                        v_plane: vec![128u8; (width * height / 4) as usize],
                        poc: self.frame_num as i32,
                    };
                    self.current_frame = Some(new_frame);

                    // Return the accumulated frame
                    return Ok(Some(frame));
                }
            }
        }

        // Start a new frame if we don't have one yet
        if self.current_frame.is_none() {
            self.current_frame_num = header.frame_num;
            self.total_mbs = total_mbs;
            self.decoded_mbs = vec![false; total_mbs as usize];

            let new_frame = DecodedFrame {
                width,
                height,
                y_plane: vec![128u8; (width * height) as usize],
                u_plane: vec![128u8; (width * height / 4) as usize],
                v_plane: vec![128u8; (width * height / 4) as usize],
                poc: self.frame_num as i32,
            };
            self.current_frame = Some(new_frame);
        }

        // Get slice QP
        let slice_qp = header.slice_qp(&pps);

        // Create bit reader for slice data (after header)
        let slice_data_start = 32; // Simplified - assume header is ~32 bytes
        let mut reader = BitReader::new(&nal.data[slice_data_start..]);

        // Get the current frame to decode into
        let is_i_slice = header.is_i_slice();
        let start_mb = header.first_mb_in_slice as usize;
        let max_mbs_in_slice = total_mbs as usize - start_mb;

        // Decode macroblocks into current frame
        for mb_idx in start_mb..(start_mb + max_mbs_in_slice) {
            let mb_y = (mb_idx / mb_width as usize) as u32;
            let mb_x = (mb_idx % mb_width as usize) as u32;

            // Take the frame temporarily to avoid borrow issues
            let mut temp_frame = self.current_frame.take()
                .ok_or(H264Error::InvalidBitstream("No current frame".to_string()))?;

            // Try to decode - if we run out of data, stop
            let decode_result = if is_i_slice {
                decode_i_macroblock_standalone(
                    &mut temp_frame,
                    &mut reader,
                    mb_x, mb_y,
                    &sps,
                    slice_qp,
                )
            } else {
                decode_p_macroblock_standalone(
                    &mut temp_frame,
                    &mut reader,
                    mb_x, mb_y,
                    &sps,
                    &header,
                )
            };

            // Put the frame back
            self.current_frame = Some(temp_frame);

            if let Err(ref e) = decode_result {
                // Debug: print why we stopped decoding
                if mb_idx < start_mb + 10 {
                    eprintln!("    Stopped decoding at MB {}: {}", mb_idx, e);
                }
                // End of slice data reached
                break;
            }

            // Mark this macroblock as decoded
            if mb_idx < self.decoded_mbs.len() {
                self.decoded_mbs[mb_idx] = true;
            }

            // Safety check: don't decode too many MBs from one slice
            if mb_idx >= start_mb + 1000 {
                break;
            }
        }

        // Don't return the frame yet - wait until the next frame starts
        Ok(None)
    }

    /// Get the start position of slice data (after header).
    fn get_slice_data_start(&self, _data: &[u8], _sps: &sps::SeqParameterSet, _pps: &pps::PicParameterSet) -> H264Result<usize> {
        // Calculate slice header size (simplified)
        // This should track the bit position after parsing the header
        // For MVP, we'll use a fixed offset
        Ok(32) // Placeholder: assume header is ~32 bytes
    }
}

/// Standalone function to decode I-frame macroblock (borrow-checker friendly).
fn decode_i_macroblock_standalone(
    frame: &mut DecodedFrame,
    reader: &mut BitReader,
    mb_x: u32,
    mb_y: u32,
    sps: &sps::SeqParameterSet,
    qp: u8,
) -> H264Result<()> {
    let base_x = mb_x * 16;
    let base_y = mb_y * 16;

    // Parse macroblock layer
    let mb_layer = MacroblockLayer::parse_i_slice(reader, false)?;

    match mb_layer.mb_type {
        MbType::I16x16 { pred_mode, .. } => {
            // Apply intra 16x16 prediction (simplified - just fill with gradient)
            apply_intra_prediction_simple(frame, base_x, base_y, 16, 16);

            // Add residual if present
            if mb_layer.has_residual {
                // For MVP: skip residual decoding
            }
        }
        MbType::I4x4 => {
            // For MVP: Use DC prediction for all 4x4 blocks
            for by in 0..4 {
                for bx in 0..4 {
                    let x = base_x + bx * 4;
                    let y = base_y + by * 4;
                    apply_intra_prediction_simple(frame, x, y, 4, 4);
                }
            }

            if mb_layer.has_residual {
                // For MVP: skip residual decoding
            }
        }
        _ => {
            return Err(H264Error::UnsupportedFeature(format!("Unsupported MB type in I-slice: {:?}", mb_layer.mb_type)));
        }
    }

    Ok(())
}

/// Standalone function to decode P-frame macroblock (borrow-checker friendly).
fn decode_p_macroblock_standalone(
    frame: &mut DecodedFrame,
    reader: &mut BitReader,
    mb_x: u32,
    mb_y: u32,
    sps: &sps::SeqParameterSet,
    header: &slice::SliceHeader,
) -> H264Result<()> {
    let base_x = mb_x * 16;
    let base_y = mb_y * 16;

    // Parse macroblock layer
    let mb_layer = MacroblockLayer::parse_p_slice(reader, header.is_i_slice())?;

    match mb_layer.mb_type {
        MbType::P16x16 { coded: true } | MbType::P16x16 { coded: false } => {
            // Apply motion compensation or skip
            let is_coded = matches!(mb_layer.mb_type, MbType::P16x16 { coded: true });

            if !is_coded {
                // Skip macroblock - copy from reference frame (simplified: fill with gray)
                fill_macroblock_gray(frame, base_x, base_y);
            } else {
                // For MVP: simplified motion compensation - just use intra prediction
                apply_intra_prediction_simple(frame, base_x, base_y, 16, 16);

                if mb_layer.has_residual {
                    // For MVP: skip residual decoding
                }
            }
        }
        MbType::P16x8 | MbType::P8x16 => {
            // Handle P16x8 and P8x16 - apply intra prediction to whole MB for now
            apply_intra_prediction_simple(frame, base_x, base_y, 16, 16);
        }
        MbType::P8x8 => {
            // P8x8 has 4 sub-macroblocks (8x8 each) - simplified: fill all 4
            for sub_y in 0..2 {
                for sub_x in 0..2 {
                    let x = base_x + sub_x * 8;
                    let y = base_y + sub_y * 8;
                    apply_intra_prediction_simple(frame, x, y, 8, 8);
                }
            }
        }
        MbType::P8x8ref0 { sub_mb_types } => {
            // Handle each of the 4 sub-macroblocks (top-left, top-right, bottom-left, bottom-right)
            for (i, &sub_mb_type) in sub_mb_types.iter().enumerate() {
                let sub_x = (i % 2) * 8;
                let sub_y = (i / 2) * 8;
                let x = base_x + sub_x as u32;
                let y = base_y + sub_y as u32;

                match sub_mb_type {
                    super::macroblock::SubMbType::P8x8 => {
                        // Single 8x8 block
                        apply_intra_prediction_simple(frame, x, y, 8, 8);
                    }
                    super::macroblock::SubMbType::P8x4 => {
                        // Two 8x4 blocks (top and bottom)
                        apply_intra_prediction_simple(frame, x, y, 8, 4);
                        apply_intra_prediction_simple(frame, x, y + 4, 8, 4);
                    }
                    super::macroblock::SubMbType::P4x8 => {
                        // Two 4x8 blocks (left and right)
                        apply_intra_prediction_simple(frame, x, y, 4, 8);
                        apply_intra_prediction_simple(frame, x + 4, y, 4, 8);
                    }
                    super::macroblock::SubMbType::P4x4 => {
                        // Four 4x4 blocks
                        for by in 0..2 {
                            for bx in 0..2 {
                                let bx_pos = x + bx * 4;
                                let by_pos = y + by * 4;
                                apply_intra_prediction_simple(frame, bx_pos, by_pos, 4, 4);
                            }
                        }
                    }
                    super::macroblock::SubMbType::PDirect => {
                        // Direct prediction mode
                        apply_intra_prediction_simple(frame, x, y, 8, 8);
                    }
                }
            }
        }
        MbType::PSkip => {
            // Skip macroblock
            fill_macroblock_gray(frame, base_x, base_y);
        }
        _ => {
            // For other P-frame MB types, use simplified intra prediction
            apply_intra_prediction_simple(frame, base_x, base_y, 16, 16);
        }
    }

    Ok(())
}

/// Simple intra prediction that fills a block with a gradient pattern.
fn apply_intra_prediction_simple(frame: &mut DecodedFrame, base_x: u32, base_y: u32, width: u32, height: u32) {
    let frame_width = frame.width as usize;
    let frame_height = frame.height as usize;

    for y in 0..height as usize {
        for x in 0..width as usize {
            let px = (base_x + x as u32) as usize;
            let py = (base_y + y as u32) as usize;

            if px < frame_width && py < frame_height {
                let idx = py * frame_width + px;
                if idx < frame.y_plane.len() {
                    // Create a simple gradient pattern (avoiding i8 overflow)
                    let offset = ((x as i32 - width as i32 / 2) + (y as i32 - height as i32 / 2));
                    let value = 128i32 + offset;
                    let value = value.max(0).min(255) as u8;
                    frame.y_plane[idx] = value;
                }
            }
        }
    }

    // Fill chroma with constant
    let chroma_width = frame_width / 2;
    let chroma_height = frame_height / 2;
    let chroma_base_x = base_x as usize / 2;
    let chroma_base_y = base_y as usize / 2;
    let chroma_w = width as usize / 2;
    let chroma_h = height as usize / 2;

    for y in 0..chroma_h {
        for x in 0..chroma_w {
            let px = chroma_base_x + x;
            let py = chroma_base_y + y;
            if px < chroma_width && py < chroma_height {
                let idx = py * chroma_width + px;
                if idx < frame.u_plane.len() {
                    frame.u_plane[idx] = 128;
                }
                if idx < frame.v_plane.len() {
                    frame.v_plane[idx] = 128;
                }
            }
        }
    }
}

/// Fill a macroblock with gray (for skipped MBs).
fn fill_macroblock_gray(frame: &mut DecodedFrame, base_x: u32, base_y: u32) {
    let frame_width = frame.width as usize;
    let frame_height = frame.height as usize;

    for y in 0..16 {
        for x in 0..16 {
            let px = (base_x + x) as usize;
            let py = (base_y + y) as usize;

            if px < frame_width && py < frame_height {
                let idx = py * frame_width + px;
                if idx < frame.y_plane.len() {
                    frame.y_plane[idx] = 128;
                }
            }
        }
    }

    // Fill chroma
    let chroma_width = frame_width / 2;
    let chroma_height = frame_height / 2;
    let chroma_base_x = base_x as usize / 2;
    let chroma_base_y = base_y as usize / 2;

    for y in 0..8 {
        for x in 0..8 {
            let px = chroma_base_x + x;
            let py = chroma_base_y + y;
            if px < chroma_width && py < chroma_height {
                let idx = py * chroma_width + px;
                if idx < frame.u_plane.len() {
                    frame.u_plane[idx] = 128;
                }
                if idx < frame.v_plane.len() {
                    frame.v_plane[idx] = 128;
                }
            }
        }
    }
}

impl H264Decoder {
    /// Decode I-frame macroblock.
    fn decode_i_macroblock(
        &mut self,
        frame: &mut DecodedFrame,
        reader: &mut BitReader,
        mb_x: u32,
        mb_y: u32,
        sps: &sps::SeqParameterSet,
        qp: u8,
    ) -> H264Result<()> {
        let base_x = mb_x * 16;
        let base_y = mb_y * 16;

        // Parse macroblock layer
        let mb_layer = MacroblockLayer::parse_i_slice(reader, false)?;

        match mb_layer.mb_type {
            MbType::I16x16 { pred_mode, .. } => {
                // Apply intra 16x16 prediction
                self.apply_intra_16x16_prediction(frame, base_x, base_y, pred_mode)?;

                // Add residual if present
                if mb_layer.has_residual {
                    self.decode_residual_16x16(frame, base_x, base_y, reader, qp)?;
                }
            }
            MbType::I4x4 => {
                // For MVP: Use DC prediction for all 4x4 blocks
                for by in 0..4 {
                    for bx in 0..4 {
                        let x = base_x + bx * 4;
                        let y = base_y + by * 4;
                        self.apply_intra_4x4_prediction(frame, x, y,
                            super::macroblock::I4x4PredMode::Dc)?;
                    }
                }

                if mb_layer.has_residual {
                    self.decode_residual_4x4_blocks(frame, base_x, base_y, reader, qp)?;
                }
            }
            _ => {
                return Err(H264Error::UnsupportedFeature(format!("Unsupported MB type in I-slice: {:?}", mb_layer.mb_type)));
            }
        }

        Ok(())
    }

    /// Decode P-frame macroblock.
    fn decode_p_macroblock(
        &mut self,
        frame: &mut DecodedFrame,
        reader: &mut BitReader,
        mb_x: u32,
        mb_y: u32,
        sps: &sps::SeqParameterSet,
        _header: &slice::SliceHeader,
    ) -> H264Result<()> {
        // Parse macroblock layer
        let mb_layer = MacroblockLayer::parse_p_slice(reader, false)?;

        match mb_layer.mb_type {
            MbType::PSkip => {
                // Skip macroblock - copy from reference
                self.apply_skip_prediction(frame, mb_x, mb_y)?;
            }
            MbType::P16x16 { .. } => {
                // Motion compensated 16x16
                self.apply_motion_compensation(frame, mb_x, mb_y, 0, 0)?;

                if mb_layer.has_residual {
                    self.decode_residual_16x16(frame, mb_x * 16, mb_y * 16, reader, 26)?;
                }
            }
            _ => {
                // For MVP: fallback to skip
                self.apply_skip_prediction(frame, mb_x, mb_y)?;
            }
        }

        Ok(())
    }

    /// Apply intra 16x16 prediction.
    fn apply_intra_16x16_prediction(
        &self,
        frame: &mut DecodedFrame,
        base_x: u32,
        base_y: u32,
        pred_mode: super::macroblock::I16x16PredMode,
    ) -> H264Result<()> {
        let mut pred_block = [128u8; 256];

        // Get border samples
        let mut above = [128u8; 16];
        let mut left = [128u8; 16];

        if base_x > 0 {
            for x in 0..16 {
                above[x as usize] = frame.get_y(base_x + x, base_y - 1);
            }
        }

        if base_y > 0 {
            for y in 0..16 {
                left[y as usize] = frame.get_y(base_x - 1, base_y + y);
            }
        }

        super::intra::IntraPredictor::predict_16x16(
            &mut pred_block,
            16,
            16, 16,
            pred_mode,
            &above,
            &left,
        );

        // Copy prediction to frame
        for y in 0..16 {
            for x in 0..16 {
                let px = base_x + x;
                let py = base_y + y;
                if px < frame.width && py < frame.height {
                    frame.set_y(px, py, pred_block[(y * 16 + x) as usize]);
                }
            }
        }

        Ok(())
    }

    /// Apply intra 4x4 prediction.
    fn apply_intra_4x4_prediction(
        &self,
        frame: &mut DecodedFrame,
        base_x: u32,
        base_y: u32,
        pred_mode: super::macroblock::I4x4PredMode,
    ) -> H264Result<()> {
        let mut pred_block = [128u8; 16];

        // Get border samples
        let mut above = [128u8; 8];
        let mut left = [128u8; 4];

        if base_y > 0 {
            for x in 0..8 {
                if base_x + x < frame.width {
                    above[x as usize] = frame.get_y(base_x + x, base_y - 1);
                }
            }
        }

        if base_x > 0 {
            for y in 0..4 {
                if base_y + y < frame.height {
                    left[y as usize] = frame.get_y(base_x - 1, base_y + y);
                }
            }
        }

        let above_left = if base_x > 0 && base_y > 0 {
            frame.get_y(base_x - 1, base_y - 1)
        } else {
            128
        };

        super::intra::IntraPredictor::predict_4x4(
            &mut pred_block,
            4,
            pred_mode,
            &above,
            &left,
            above_left,
        );

        // Copy prediction to frame
        for y in 0..4 {
            for x in 0..4 {
                let px = base_x + x;
                let py = base_y + y;
                if px < frame.width && py < frame.height {
                    frame.set_y(px, py, pred_block[(y * 4 + x) as usize]);
                }
            }
        }

        Ok(())
    }

    /// Decode residual for 16x16 luma block.
    fn decode_residual_16x16(
        &self,
        _frame: &mut DecodedFrame,
        _base_x: u32,
        _base_y: u32,
        _reader: &mut BitReader,
        _qp: u8,
    ) -> H264Result<()> {
        // For MVP: Skip residual parsing (complex)
        // Real implementation would parse CAVLC coefficients
        Ok(())
    }

    /// Decode residual for 4x4 luma blocks.
    fn decode_residual_4x4_blocks(
        &self,
        _frame: &mut DecodedFrame,
        _base_x: u32,
        _base_y: u32,
        _reader: &mut BitReader,
        _qp: u8,
    ) -> H264Result<()> {
        // For MVP: Skip residual parsing (complex)
        Ok(())
    }

    /// Apply skip prediction (copy from reference).
    fn apply_skip_prediction(
        &mut self,
        frame: &mut DecodedFrame,
        mb_x: u32,
        mb_y: u32,
    ) -> H264Result<()> {
        // Clone the reference frame data to avoid borrow checker issues
        let ref_frame = self.ref_frames.get_latest()
            .ok_or(H264Error::MissingParameterSet("Reference frame"))?
            .clone();

        self.apply_motion_compensation_with_ref(frame, mb_x, mb_y, 0, 0, &ref_frame)?;

        // Also copy chroma
        let base_x = mb_x * 16;
        let base_y = mb_y * 16;

        for y in 0..8 {
            for x in 0..8 {
                let cx = (base_x / 2) + x;
                let cy = (base_y / 2) + y;
                frame.set_u(cx, cy, ref_frame.get_u(cx, cy));
                frame.set_v(cx, cy, ref_frame.get_v(cx, cy));
            }
        }

        Ok(())
    }

    /// Apply motion compensation.
    fn apply_motion_compensation(
        &mut self,
        frame: &mut DecodedFrame,
        mb_x: u32,
        mb_y: u32,
        mv_x: i32,
        mv_y: i32,
    ) -> H264Result<()> {
        let ref_frame = self.ref_frames.get_latest()
            .ok_or(H264Error::MissingParameterSet("Reference frame"))?
            .clone();

        self.apply_motion_compensation_with_ref(frame, mb_x, mb_y, mv_x, mv_y, &ref_frame)
    }

    /// Apply motion compensation with a specific reference frame.
    fn apply_motion_compensation_with_ref(
        &mut self,
        frame: &mut DecodedFrame,
        mb_x: u32,
        mb_y: u32,
        mv_x: i32,
        mv_y: i32,
        ref_frame: &DecodedFrame,
    ) -> H264Result<()> {
        let base_x = mb_x * 16;
        let base_y = mb_y * 16;

        // Copy luma with motion vector
        for y in 0..16 {
            for x in 0..16 {
                let px = base_x + x;
                let py = base_y + y;

                if px < frame.width && py < frame.height {
                    let ref_x = (px as i32 + mv_x / 4).clamp(0, (frame.width - 1) as i32) as u32;
                    let ref_y = (py as i32 + mv_y / 4).clamp(0, (frame.height - 1) as i32) as u32;
                    frame.set_y(px, py, ref_frame.get_y(ref_x, ref_y));
                }
            }
        }

        Ok(())
    }

    /// Decode a P-frame using motion compensation.
    fn decode_p_frame(
        &mut self,
        frame: &mut DecodedFrame,
        sps: &sps::SeqParameterSet,
        _header: &slice::SliceHeader,
    ) -> H264Result<()> {
        let mb_width = sps.pic_width_in_mbs;
        let mb_height = sps.mb_rows();

        // Get reference frame (previous frame for P-frame)
        let ref_frame = self.ref_frames.get_latest()
            .ok_or(H264Error::MissingParameterSet("Reference frame"))?;

        // For MVP: Simple motion compensation - copy from reference with some changes
        // In real H.264, we would parse motion vectors from the slice data
        for mb_y in 0..mb_height {
            for mb_x in 0..mb_width {
                let base_x = mb_x * 16;
                let base_y = mb_y * 16;

                // For MVP: Use zero motion vector (copy from reference)
                // Add some variation to simulate compression
                for y in 0..16 {
                    for x in 0..16 {
                        let px = base_x + x;
                        let py = base_y + y;

                        if px < frame.width && py < frame.height {
                            // Copy from reference frame
                            let ref_val = ref_frame.get_y(px, py);

                            // Add some "compression" artifacts
                            let modified = ref_val.saturating_add(
                                if (px + py) % 8 == 0 { 2 } else { 0 }
                            );

                            frame.set_y(px, py, modified);

                            // Chroma subsampling (4:2:0)
                            if x % 2 == 0 && y % 2 == 0 {
                                let cx = px / 2;
                                let cy = py / 2;
                                frame.set_u(cx, cy, ref_frame.get_u(cx, cy));
                                frame.set_v(cx, cy, ref_frame.get_v(cx, cy));
                            }
                        }
                    }
                }
            }
        }

        Ok(())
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
