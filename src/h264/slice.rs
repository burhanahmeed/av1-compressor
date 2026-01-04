//! Slice header parsing.

use super::bitreader::BitReader;
use super::H264Result;

/// Slice header.
#[derive(Clone, Debug)]
pub struct SliceHeader {
    /// First macroblock in slice
    pub first_mb_in_slice: u32,

    /// Slice type
    pub slice_type: u32,

    /// PPS ID
    pub pps_id: u32,

    /// Frame number
    pub frame_num: u32,

    /// Field picture flag
    pub field_pic_flag: bool,

    /// Bottom field flag
    pub bottom_field_flag: bool,

    /// IDR picture flag
    pub idr_pic_flag: bool,

    /// IDR picture ID
    pub idr_pic_id: u32,

    /// Pic order count LSB
    pub pic_order_cnt_lsb: u32,

    /// Delta pic order cnt bottom
    pub delta_pic_order_cnt_bottom: i32,

    /// Delta pic order cnt (for type 1)
    pub delta_pic_order_cnt: [i32; 2],

    /// Redundant pic cnt
    pub redundant_pic_cnt: u32,

    /// Direct spatial mov pred flag
    pub direct_spatial_mv_pred_flag: bool,

    /// Num ref idx active override flag
    pub num_ref_idx_active_override_flag: bool,

    /// Num ref idx L0 active minus 1
    pub num_ref_idx_l0_active_minus1: u32,

    /// Num ref idx L1 active minus 1
    pub num_ref_idx_l1_active_minus1: u32,

    /// Cabac init idc
    pub cabac_init_idc: u8,

    /// Slice qp delta
    pub slice_qp_delta: i32,

    /// Disable deblocking filter idc
    pub disable_deblocking_filter_idc: u8,

    /// Slice alpha c0 offset
    pub slice_alpha_c0_offset_div2: i32,

    /// slice beta offset
    pub slice_beta_offset_div2: i32,
}

impl SliceHeader {
    /// Parse slice header from bitstream.
    pub fn parse(
        data: &[u8],
        sps: &super::sps::SeqParameterSet,
        pps: &super::pps::PicParameterSet,
        nal_type: super::nal::NalType,
    ) -> H264Result<Self> {
        let mut reader = BitReader::new(data);

        // first_mb_in_slice
        let first_mb_in_slice = reader.read_ue()?;

        // slice_type
        let slice_type = reader.read_ue()?;

        // pic_parameter_set_id
        let pps_id = reader.read_ue()?;

        // frame_num
        let frame_num = reader.read_bits(sps.log2_max_frame_num)? as u32;

        // field_pic_flag
        let field_pic_flag = if !sps.frame_mbs_only_flag {
            reader.read_bit()?
        } else {
            false
        };

        let bottom_field_flag = if field_pic_flag {
            reader.read_bit()?
        } else {
            false
        };

        // idr_pic_id (only for IDR slices)
        let idr_pic_flag = nal_type == super::nal::NalType::IdrSlice;
        let idr_pic_id = if idr_pic_flag {
            reader.read_ue()?
        } else {
            0
        };

        // Pic order count (simplified)
        let pic_order_cnt_lsb = 0;
        let delta_pic_order_cnt_bottom = 0;
        let delta_pic_order_cnt = [0, 0];

        // redundant_pic_cnt
        let redundant_pic_cnt = if pps.redundant_pic_cnt_present_flag {
            reader.read_ue()?
        } else {
            0
        };

        // direct_spatial_mv_pred_flag
        let direct_spatial_mv_pred_flag = reader.read_bit()?;

        // num_ref_idx_active_override_flag
        let num_ref_idx_active_override_flag = reader.read_bit()?;

        let num_ref_idx_l0_active_minus1 = if num_ref_idx_active_override_flag {
            reader.read_ue()?
        } else {
            pps.num_ref_idx_l0_default_active_minus1
        };

        let num_ref_idx_l1_active_minus1 = if num_ref_idx_active_override_flag {
            reader.read_ue()?
        } else {
            pps.num_ref_idx_l1_default_active_minus1
        };

        // cabac_init_idc (if CABAC)
        let cabac_init_idc = if pps.is_cabac() {
            reader.read_ue()? as u8
        } else {
            0
        };

        // slice_qp_delta
        let slice_qp_delta = reader.read_se()?;

        // deblocking filter params
        let disable_deblocking_filter_idc = if pps.deblocking_filter_control_present_flag {
            reader.read_ue()? as u8
        } else {
            0
        };

        let slice_alpha_c0_offset_div2 = if disable_deblocking_filter_idc != 1 {
            reader.read_se()?
        } else {
            0
        };

        let slice_beta_offset_div2 = if disable_deblocking_filter_idc != 1 {
            reader.read_se()?
        } else {
            0
        };

        Ok(SliceHeader {
            first_mb_in_slice,
            slice_type,
            pps_id,
            frame_num,
            field_pic_flag,
            bottom_field_flag,
            idr_pic_flag,
            idr_pic_id,
            pic_order_cnt_lsb,
            delta_pic_order_cnt_bottom,
            delta_pic_order_cnt,
            redundant_pic_cnt,
            direct_spatial_mv_pred_flag,
            num_ref_idx_active_override_flag,
            num_ref_idx_l0_active_minus1,
            num_ref_idx_l1_active_minus1,
            cabac_init_idc,
            slice_qp_delta,
            disable_deblocking_filter_idc,
            slice_alpha_c0_offset_div2,
            slice_beta_offset_div2,
        })
    }

    /// Get slice QP
    pub fn slice_qp(&self, pps: &super::pps::PicParameterSet) -> u8 {
        let base_qp = pps.pic_init_qp() as i32;
        let qp = base_qp + self.slice_qp_delta;
        qp.clamp(0, 51) as u8
    }

    /// Check if this is an I-slice
    pub fn is_i_slice(&self) -> bool {
        // Slice types: 2, 7 are I slices
        self.slice_type == 2 || self.slice_type == 7
    }

    /// Check if this is an IDR slice
    pub fn is_idr(&self) -> bool {
        self.idr_pic_flag
    }
}
