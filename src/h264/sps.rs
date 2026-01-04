//! Sequence Parameter Set (SPS) parsing.

use super::bitreader::BitReader;
use super::H264Result;

/// Sequence Parameter Set.
#[derive(Clone, Debug)]
pub struct SeqParameterSet {
    /// Profile identifier
    pub profile_idc: u8,

    /// Profile compatibility
    pub profile_compatibility: u8,

    /// Level identifier
    pub level_idc: u8,

    /// SPS ID
    pub sps_id: u32,

    /// Chroma format (0=monochrome, 1=4:2:0, 2=4:2:2, 3=4:4:4)
    pub chroma_format_idc: u32,

    /// Separate color plane flag
    pub separate_colour_plane_flag: bool,

    /// Picture width in macroblocks
    pub pic_width_in_mbs: u32,

    /// Picture height in map units
    pub pic_height_in_map_units: u32,

    /// Frame mbs only flag
    pub frame_mbs_only_flag: bool,

    /// Frame cropping flag
    pub frame_cropping_flag: bool,

    /// Frame crop left offset
    pub frame_crop_left_offset: u32,

    /// Frame crop right offset
    pub frame_crop_right_offset: u32,

    /// Frame crop top offset
    pub frame_crop_top_offset: u32,

    /// Frame crop bottom offset
    pub frame_crop_bottom_offset: u32,

    /// VUI parameters present flag
    pub vui_parameters_present_flag: bool,

    /// Derived: width in pixels (cropped)
    pub width: u32,

    /// Derived: height in pixels (cropped)
    pub height: u32,

    /// Derived: number of macroblocks
    pub num_mbs: u32,

    /// Derived: max frame num
    pub max_frame_num: u32,

    /// Log2 max frame num
    pub log2_max_frame_num: u8,
}

impl SeqParameterSet {
    /// Parse SPS from RBSP data.
    pub fn parse(data: &[u8]) -> H264Result<Self> {
        let mut reader = BitReader::new(data);

        let profile_idc = reader.read_bits(8)? as u8;
        let profile_compatibility = reader.read_bits(8)? as u8;
        let level_idc = reader.read_bits(8)? as u8;

        // seq_parameter_set_id
        let sps_id = reader.read_ue()?;

        // chroma_format_idc (for profiles 66, 77, 88 - Baseline, Main, Extended)
        // For High Profile (100, 110, 122, etc.), chroma_format_idc is also present
        let chroma_format_idc = if profile_idc == 66 || profile_idc == 77 || profile_idc == 88 {
            1 // Baseline, Main, Extended profiles use 4:2:0
        } else {
            // High Profile: read chroma_format_idc from bitstream
            reader.read_ue()?
        };

        let separate_colour_plane_flag = if chroma_format_idc == 3 {
            reader.read_bit()?
        } else {
            false
        };

        // log2_max_frame_num_minus4
        let log2_max_frame_num_minus4 = reader.read_ue()?;
        let log2_max_frame_num = (log2_max_frame_num_minus4 + 4) as u8;
        let max_frame_num = 1 << log2_max_frame_num;

        // pic_order_cnt_type
        let pic_order_cnt_type = reader.read_ue()?;

        if pic_order_cnt_type == 0 {
            // log2_max_pic_order_cnt_lsb_minus4
            reader.read_ue()?;
        } else if pic_order_cnt_type == 1 {
            // delta_pic_order_always_zero_flag
            reader.read_bit()?;
            // offset_for_non_ref_pic
            reader.read_se()?;
            // offset_for_top_to_bottom_field
            reader.read_se()?;
            // num_ref_frames_in_pic_order_cnt_cycle
            let num_cycle = reader.read_ue()?;
            for _ in 0..num_cycle {
                reader.read_se()?;
            }
        }

        // num_ref_frames
        let _num_ref_frames = reader.read_ue()?;
        // gaps_in_frame_num_value_allowed_flag
        reader.read_bit()?;

        // pic_width_in_mbs_minus1
        let pic_width_in_mbs_minus1 = reader.read_ue()?;
        let pic_width_in_mbs = pic_width_in_mbs_minus1 + 1;

        // pic_height_in_map_units_minus1
        let pic_height_in_map_units_minus1 = reader.read_ue()?;
        let pic_height_in_map_units = pic_height_in_map_units_minus1 + 1;

        // frame_mbs_only_flag
        let frame_mbs_only_flag = reader.read_bit()?;

        // mb_adaptive_frame_field_flag
        if !frame_mbs_only_flag {
            reader.read_bit()?;
        }

        // direct_8x8_inference_flag
        reader.read_bit()?;

        // frame_cropping_flag
        let frame_cropping_flag = reader.read_bit()?;

        let mut frame_crop_left_offset = 0;
        let mut frame_crop_right_offset = 0;
        let mut frame_crop_top_offset = 0;
        let mut frame_crop_bottom_offset = 0;

        if frame_cropping_flag {
            frame_crop_left_offset = reader.read_ue()?;
            frame_crop_right_offset = reader.read_ue()?;
            frame_crop_top_offset = reader.read_ue()?;
            frame_crop_bottom_offset = reader.read_ue()?;
        }

        // vui_parameters_present_flag
        let vui_parameters_present_flag = reader.read_bit()?;

        // Calculate derived values
        let width = (pic_width_in_mbs * 16) - (frame_crop_left_offset + frame_crop_right_offset) * 2;
        let height = if frame_mbs_only_flag {
            (pic_height_in_map_units * 16) - (frame_crop_top_offset + frame_crop_bottom_offset) * 2
        } else {
            (pic_height_in_map_units * 32) - (frame_crop_top_offset + frame_crop_bottom_offset) * 2
        };

        let num_mbs = pic_width_in_mbs * pic_height_in_map_units;

        Ok(SeqParameterSet {
            profile_idc,
            profile_compatibility,
            level_idc,
            sps_id,
            chroma_format_idc,
            separate_colour_plane_flag,
            pic_width_in_mbs,
            pic_height_in_map_units,
            frame_mbs_only_flag,
            frame_cropping_flag,
            frame_crop_left_offset,
            frame_crop_right_offset,
            frame_crop_top_offset,
            frame_crop_bottom_offset,
            vui_parameters_present_flag,
            width,
            height,
            num_mbs,
            max_frame_num,
            log2_max_frame_num,
        })
    }

    /// Get the macroblock size in pixels (always 16x16)
    pub fn mb_size(&self) -> (u32, u32) {
        (16, 16)
    }

    /// Get the number of macroblocks per row
    pub fn mbs_per_row(&self) -> u32 {
        self.pic_width_in_mbs
    }

    /// Get the number of macroblock rows
    pub fn mb_rows(&self) -> u32 {
        if self.frame_mbs_only_flag {
            self.pic_height_in_map_units
        } else {
            self.pic_height_in_map_units * 2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_sps() {
        // Minimal SPS data for baseline profile
        // profile=66, level=10, width=320, height=240
        let sps_data = [
            0x42, 0xE0, 0x0A,  // profile_idc=66, constraints=0xE0, level=10
            0x89,              // sps_id=1 (01001)
            0x00,              // chroma_format_idc=0
            0x00,              // bit (padding)
            0x01,              // log2_max_frame_num_minus4=0
            0x00,              // pic_order_cnt_type=0
            0x00,              // log2_max_pic_order_cnt_lsb_minus4=0
            0x00,              // num_ref_frames=0
            0x00, 0x00,        // gaps_in_frame_num=0
            0x3C,              // pic_width_in_mbs_minus1=19 (320=20*16)
            0x0E,              // pic_height_in_map_units_minus1=15 (240=15*16)
            0x01,              // frame_mbs_only=1
            0x00,              // direct_8x8=0
            0x00,              // frame_cropping=0
            0x00,              // vui=0
        ];

        let sps = SeqParameterSet::parse(&sps_data).unwrap();

        assert_eq!(sps.profile_idc, 66);
        assert_eq!(sps.sps_id, 1);
        assert_eq!(sps.width, 320);
        assert_eq!(sps.height, 240);
        assert_eq!(sps.pic_width_in_mbs, 20);
        assert_eq!(sps.pic_height_in_map_units, 15);
    }
}
