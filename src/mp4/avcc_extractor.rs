//! Extract avcC configuration from MP4 file.

use std::io::Read;

/// Extract avcC configuration from MP4 file data.
pub fn extract_avcc_from_mp4(data: &[u8]) -> Option<Vec<u8>> {
    // Search for avcC box in the MP4 data
    // avcC is typically inside stsd -> avc1 -> avcC

    // Look for avcC box type (0x61766343 = "avcC")
    let mut pos = 0;
    while pos + 8 <= data.len() {
        let size = u32::from_be_bytes([
            data[pos], data[pos + 1], data[pos + 2], data[pos + 3]
        ]) as usize;
        let box_type = &data[pos + 4..pos + 8];

        if box_type == b"avcC" {
            // Found avcC box
            let avcc_data = data[pos + 8..pos + 8 + size].to_vec();
            return Some(avcc_data);
        }

        pos += 8 + size.min(1); // Move to next box
    }

    None
}

/// Simple heuristic to detect if video data is H.264 and extract SPS/PPS.
pub fn detect_h264_config(data: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    // Try to find SPS (type 7) and PPS (type 8) in the data
    // In MP4, these are in avcC, not in the video stream

    // For now, return None - proper avcC parsing is needed
    None
}
