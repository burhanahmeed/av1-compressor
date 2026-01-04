//! Picture Parameter Set (PPS) parsing.

use super::bitreader::BitReader;
use super::H264Result;

/// Picture Parameter Set.
#[derive(Clone, Debug)]
pub struct PicParameterSet {
    /// PPS ID
    pub pps_id: u32,

    /// SPS ID
    pub sps_id: u32,

    /// Entropy coding mode flag (0=CAVLC, 1=CABAC)
    pub entropy_coding_mode_flag: bool,

    /// Bottom field pic order in frame present flag
    pub bottom_field_pic_order_in_frame_present_flag: bool,

    /// Number of slice groups
    pub num_slice_groups_minus1: u32,

    /// Number of reference index l0
    pub num_ref_idx_l0_default_active_minus1: u32,

    /// Number of reference index l1
    pub num_ref_idx_l1_default_active_minus1: u32,

    /// Weighted pred flag
    pub weighted_pred_flag: bool,

    /// Weighted bipred idc
    pub weighted_bipred_idc: u8,

    /// Pic init QP
    pub pic_init_qp_minus26: i32,

    /// Pic init QS
    pub pic_init_qs_minus26: i32,

    /// Chroma QP index offset
    pub chroma_qp_index_offset: i32,

    /// Deblocking filter control present flag
    pub deblocking_filter_control_present_flag: bool,

    /// Constrained intra pred flag
    pub constrained_intra_pred_flag: bool,

    /// Redundant pic cnt present flag
    pub redundant_pic_cnt_present_flag: bool,

    // Transform 8x8 mode flag (used in high profile)
    pub transform_8x8_mode_flag: bool,
}

impl PicParameterSet {
    /// Parse PPS from RBSP data.
    pub fn parse(data: &[u8]) -> H264Result<Self> {
        let mut reader = BitReader::new(data);

        // pic_parameter_set_id
        let pps_id = reader.read_ue()?;

        // seq_parameter_set_id
        let sps_id = reader.read_ue()?;

        // entropy_coding_mode_flag
        let entropy_coding_mode_flag = reader.read_bit()?;

        // bottom_field_pic_order_in_frame_present_flag
        let bottom_field_pic_order_in_frame_present_flag = reader.read_bit()?;

        // num_slice_groups_minus1
        let num_slice_groups_minus1 = reader.read_ue()?;

        // For now, assume no slice groups
        if num_slice_groups_minus1 > 0 {
            return Err(super::H264Error::UnsupportedFeature(
                "Slice groups not supported".to_string(),
            ));
        }

        // num_ref_idx_l0_default_active_minus1
        let num_ref_idx_l0_default_active_minus1 = reader.read_ue()?;

        // num_ref_idx_l1_default_active_minus1
        let num_ref_idx_l1_default_active_minus1 = reader.read_ue()?;

        // weighted_pred_flag
        let weighted_pred_flag = reader.read_bit()?;

        // weighted_bipred_idc
        let weighted_bipred_idc = reader.read_bits(2)? as u8;

        // pic_init_qp_minus26
        let pic_init_qp_minus26 = reader.read_se()?;

        // pic_init_qs_minus26
        let pic_init_qs_minus26 = reader.read_se()?;

        // chroma_qp_index_offset
        let chroma_qp_index_offset = reader.read_se()?;

        // deblocking_filter_control_present_flag
        let deblocking_filter_control_present_flag = reader.read_bit()?;

        // constrained_intra_pred_flag
        let constrained_intra_pred_flag = reader.read_bit()?;

        // redundant_pic_cnt_present_flag
        let redundant_pic_cnt_present_flag = reader.read_bit()?;

        // Check for more data (transform_8x8_mode_flag in high profile)
        let mut transform_8x8_mode_flag = false;

        // Simple heuristic: if we have more than 2 bytes left, parse transform_8x8_mode_flag
        if reader.remaining_bytes() > 0 {
            // transform_8x8_mode_flag
            transform_8x8_mode_flag = reader.read_bit()?;
        }

        Ok(PicParameterSet {
            pps_id,
            sps_id,
            entropy_coding_mode_flag,
            bottom_field_pic_order_in_frame_present_flag,
            num_slice_groups_minus1,
            num_ref_idx_l0_default_active_minus1,
            num_ref_idx_l1_default_active_minus1,
            weighted_pred_flag,
            weighted_bipred_idc,
            pic_init_qp_minus26,
            pic_init_qs_minus26,
            chroma_qp_index_offset,
            deblocking_filter_control_present_flag,
            constrained_intra_pred_flag,
            redundant_pic_cnt_present_flag,
            transform_8x8_mode_flag,
        })
    }

    /// Get the initial QP value
    pub fn pic_init_qp(&self) -> u8 {
        (26 + self.pic_init_qp_minus26) as u8
    }

    /// Check if CABAC is used
    pub fn is_cabac(&self) -> bool {
        self.entropy_coding_mode_flag
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_pps() {
        // Minimal PPS data
        let pps_data = [
            0x04,  // pps_id=1
            0x1F,  // sps_id=1
            0x00,  // entropy_coding=0 (CAVLC)
            0x00,  // bottom_field=0
            0x00,  // num_slice_groups=0
            0x00,  // num_ref_idx_l0=0
            0x00,  // num_ref_idx_l1=0
            0x00,  // weighted_pred=0
            0x00,  // weighted_bipred=0
            0x00,  // pic_init_qp_minus26=0
            0x00,  // pic_init_qs_minus26=0
            0x00,  // chroma_qp_offset=0
            0x00,  // deblocking=0
            0x00,  // constrained_intra=0
            0x00,  // redundant_pic_cnt=0
        ];

        let pps = PicParameterSet::parse(&pps_data).unwrap();

        assert_eq!(pps.pps_id, 1);
        assert_eq!(pps.sps_id, 1);
        assert!(!pps.entropy_coding_mode_flag); // CAVLC
        assert_eq!(pps.pic_init_qp(), 26);
    }
}
