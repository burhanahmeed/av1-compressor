//! MP4 Parser - Read and parse MP4 files.
//!
//! This module provides functionality to parse MP4 container files
//! and extract video data and metadata.

use std::io::{self, Read};
use super::boxes::BoxType;

/// MP4 file metadata extracted from parsing.
#[derive(Clone, Debug)]
pub struct Mp4Metadata {
    /// Video width in pixels
    pub width: u32,

    /// Video height in pixels
    pub height: u32,

    /// Timescale (units per second)
    pub timescale: u32,

    /// Duration in timescale units
    pub duration: u64,

    /// Frame rate numerator
    pub fps_num: u32,

    /// Frame rate denominator
    pub fps_den: u32,

    /// Video codec (4CC like "av01", "avc1")
    pub codec: BoxType,

    /// Number of frames/samples
    pub frame_count: u32,
}

/// Parsed MP4 file data.
#[derive(Clone, Debug)]
pub struct Mp4File {
    /// File metadata
    pub metadata: Mp4Metadata,

    /// Raw video data (codec frames, e.g., H.264 NAL units or AV1 OBUs)
    pub video_data: Vec<u8>,

    /// Frame/sample sizes for parsing individual frames
    pub frame_sizes: Vec<u32>,

    /// Frame/sample offsets within video_data
    pub frame_offsets: Vec<u64>,

    /// AVC decoder configuration record (for H.264)
    pub avcc: Option<crate::mp4::boxes::AvcCBox>,
}

impl Mp4File {
    /// Get the total number of frames
    pub fn frame_count(&self) -> usize {
        self.frame_sizes.len()
    }

    /// Get a specific frame's data
    pub fn get_frame(&self, index: usize) -> Option<&[u8]> {
        if index >= self.frame_count() {
            return None;
        }

        let offset = self.frame_offsets[index] as usize;
        let size = self.frame_sizes[index] as usize;

        if offset + size <= self.video_data.len() {
            Some(&self.video_data[offset..offset + size])
        } else {
            None
        }
    }
}

/// MP4 parser result.
pub type ParseResult<T> = Result<T, ParseError>;

/// MP4 parsing errors.
#[derive(Debug)]
pub enum ParseError {
    /// IO error
    Io(io::Error),

    /// Invalid box size
    InvalidBoxSize { size: u64, box_type: String },

    /// Unexpected box type
    UnexpectedBox { expected: String, found: String },

    /// Missing required box
    MissingBox(String),

    /// Unsupported codec
    UnsupportedCodec(String),

    /// Invalid data format
    InvalidData(String),
}

impl From<io::Error> for ParseError {
    fn from(err: io::Error) -> Self {
        ParseError::Io(err)
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ParseError::Io(e) => write!(f, "IO error: {}", e),
            ParseError::InvalidBoxSize { size, box_type } => {
                write!(f, "Invalid box size {} for {}", size, box_type)
            }
            ParseError::UnexpectedBox { expected, found } => {
                write!(f, "Expected {}, found {}", expected, found)
            }
            ParseError::MissingBox(box_type) => {
                write!(f, "Missing required box: {}", box_type)
            }
            ParseError::UnsupportedCodec(codec) => {
                write!(f, "Unsupported codec: {}", codec)
            }
            ParseError::InvalidData(msg) => {
                write!(f, "Invalid data: {}", msg)
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// Box header information.
#[derive(Clone, Copy, Debug)]
struct BoxHeader {
    size: u32,
    box_type: [u8; 4],
}

impl BoxHeader {
    fn new(size: u32, box_type: [u8; 4]) -> Self {
        Self { size, box_type }
    }

    fn box_type_str(&self) -> String {
        String::from_utf8_lossy(&self.box_type).to_string()
    }
}

/// Track information from parsing.
#[derive(Clone, Debug)]
struct TrakInfo {
    width: u32,
    height: u32,
    codec: [u8; 4],
    sample_count: u32,
    avcc: Option<Vec<u8>>,  // Raw avcC box data
}

/// MP4 Parser.
///
/// Parses MP4 files and extracts video data and metadata.
pub struct Mp4Parser {
    /// File position tracking
    position: u64,

    /// File size
    file_size: u64,
}

impl Mp4Parser {
    /// Create a new MP4 parser.
    pub fn new() -> Self {
        Self {
            position: 0,
            file_size: 0,
        }
    }

    /// Parse an MP4 file from a reader.
    pub fn parse<R: Read>(&mut self, reader: &mut R) -> ParseResult<Mp4File> {
        // For simplicity, read entire file into buffer
        let mut buffer = Vec::new();
        reader.read_to_end(&mut buffer)?;

        self.file_size = buffer.len() as u64;
        self.position = 0;

        // Parse boxes
        let mut metadata = None;
        let mut video_data = Vec::new();
        let mut frame_sizes = Vec::new();
        let mut frame_offsets = Vec::new();
        let mut parsed_avcc = None;

        let mut pos = 0;
        while pos + 8 <= buffer.len() {
            let box_header = self.read_box_header(&buffer[pos..])?;
            let box_size = box_header.size as u64;
            let box_type = box_header.box_type;
            let payload_start = pos + 8;
            let payload_end = pos + box_size as usize;

            if payload_end > buffer.len() {
                return Err(ParseError::InvalidBoxSize {
                    size: box_size,
                    box_type: box_header.box_type_str(),
                });
            }

            match &box_type {
                b"ftyp" => {
                    // File type box - skip for now
                    tracing::debug!("Found ftyp box");
                }
                b"moov" => {
                    tracing::debug!("Found moov box");
                    let (meta, avcc_raw) = self.parse_moov(&buffer[payload_start..payload_end])?;
                    metadata = Some(meta);

                    // Parse avcC box if found
                    if let Some(avcc_bytes) = avcc_raw {
                        use crate::mp4::boxes::AvcCBox;
                        match AvcCBox::parse(&avcc_bytes) {
                            Ok(avcc) => {
                                tracing::info!("Parsed avcC: {} SPS, {} PPS", avcc.num_sps, avcc.num_pps);
                                parsed_avcc = Some(avcc);
                            }
                            Err(e) => {
                                tracing::warn!("Failed to parse avcC box: {}", e);
                            }
                        }
                    }
                }
                b"mdat" => {
                    tracing::debug!("Found mdat box");
                    // Extract video data (skip 8 byte header)
                    video_data = buffer[payload_start..payload_end].to_vec();
                }
                b"free" | b"skip" => {
                    // Skip free/placeholder boxes
                }
                _ => {
                    tracing::debug!("Skipping box: {:?}", String::from_utf8_lossy(&box_type));
                }
            }

            pos = payload_end;
            self.position = pos as u64;
        }

        let metadata = metadata.ok_or(ParseError::MissingBox("moov".to_string()))?;

        // Parse frame information from metadata (sample sizes)
        // For now, treat entire mdat as one frame (simplified)
        frame_sizes.push(video_data.len() as u32);
        frame_offsets.push(0);

        Ok(Mp4File {
            metadata,
            video_data,
            frame_sizes,
            frame_offsets,
            avcc: parsed_avcc,
        })
    }

    /// Read a box header from data.
    fn read_box_header(&self, data: &[u8]) -> ParseResult<BoxHeader> {
        if data.len() < 8 {
            return Err(ParseError::InvalidData(
                "Not enough data for box header".to_string(),
            ));
        }

        let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as u64;
        let box_type = [data[4], data[5], data[6], data[7]];

        // Handle extended size (size == 1 means 64-bit size follows)
        let actual_size = if size == 1 {
            if data.len() < 16 {
                return Err(ParseError::InvalidData(
                    "Not enough data for extended size".to_string(),
                ));
            }
            u64::from_be_bytes([
                data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
            ])
        } else if size == 0 {
            // Size extends to end of file
            self.file_size - self.position
        } else {
            size
        };

        Ok(BoxHeader::new(actual_size as u32, box_type))
    }

    /// Parse the moov box to extract metadata.
    fn parse_moov(&self, data: &[u8]) -> ParseResult<(Mp4Metadata, Option<Vec<u8>>)> {
        let mut pos = 0;

        let mut width = 0;
        let mut height = 0;
        let mut timescale = 90000;
        let mut duration = 0u64;
        let mut codec = [0u8; 4];
        let mut frame_count = 1u32;
        let mut avcc_data = None;

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as u64;
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
            let payload_start = pos + 8;
            let payload_end = pos + size as usize;

            if payload_end > data.len() {
                break;
            }

            match &box_type {
                b"mvhd" => {
                    tracing::debug!("Found mvhd box");
                    (timescale, duration) = self.parse_mvhd(&data[payload_start..payload_end])?;
                }
                b"trak" => {
                    tracing::debug!("Found trak box");
                    let trak_info = self.parse_trak(&data[payload_start..payload_end])?;
                    width = trak_info.width;
                    height = trak_info.height;
                    codec = trak_info.codec;
                    frame_count = trak_info.sample_count;
                    avcc_data = trak_info.avcc;
                }
                _ => {}
            }

            pos = payload_end;
        }

        // Calculate FPS from duration and frame count
        let fps_num = if duration > 0 {
            (frame_count as u64 * timescale as u64 / duration) as u32
        } else {
            30
        };
        let fps_den = 1;

        let metadata = Mp4Metadata {
            width,
            height,
            timescale,
            duration,
            fps_num,
            fps_den,
            codec: BoxType::new(codec[0], codec[1], codec[2], codec[3]),
            frame_count,
        };

        Ok((metadata, avcc_data))
    }

    /// Parse mvhd box (movie header).
    fn parse_mvhd(&self, data: &[u8]) -> ParseResult<(u32, u64)> {
        if data.len() < 20 {
            return Err(ParseError::InvalidData("mvhd too short".to_string()));
        }

        let version = data[0];
        let timescale_offset = if version == 1 { 20 } else { 12 };

        // Skip version (1) + flags (3) + creation/modification time
        let timescale = u32::from_be_bytes([
            data[timescale_offset],
            data[timescale_offset + 1],
            data[timescale_offset + 2],
            data[timescale_offset + 3],
        ]);

        let duration = if version == 1 {
            u64::from_be_bytes([
                data[timescale_offset + 4],
                data[timescale_offset + 5],
                data[timescale_offset + 6],
                data[timescale_offset + 7],
                data[timescale_offset + 8],
                data[timescale_offset + 9],
                data[timescale_offset + 10],
                data[timescale_offset + 11],
            ])
        } else {
            u32::from_be_bytes([
                data[timescale_offset + 4],
                data[timescale_offset + 5],
                data[timescale_offset + 6],
                data[timescale_offset + 7],
            ]) as u64
        };

        Ok((timescale, duration))
    }

    /// Parse trak box (track).
    fn parse_trak(&self, data: &[u8]) -> ParseResult<TrakInfo> {
        let mut pos = 0;

        let mut width = 0;
        let mut height = 0;
        let mut codec = [0u8; 4];
        let mut sample_count = 1u32;
        let mut avcc = None;

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
            let payload_start = pos + 8;
            let payload_end = pos + size;

            if payload_end > data.len() {
                break;
            }

            match &box_type {
                b"tkhd" => {
                    tracing::debug!("Found tkhd box");
                    let tkhd_info = self.parse_tkhd(&data[payload_start..payload_end])?;
                    width = tkhd_info.0;
                    height = tkhd_info.1;
                }
                b"mdia" => {
                    eprintln!("DEBUG: Found mdia box, payload size = {} bytes", payload_end - payload_start);
                    let mdia_info = self.parse_mdia(&data[payload_start..payload_end])?;
                    codec = mdia_info.0;
                    sample_count = mdia_info.1;

                    // Search for avcC in the mdia payload
                    let mdia_payload = &data[payload_start..payload_end];
                    eprintln!("DEBUG: Searching for avcC in mdia payload of {} bytes", mdia_payload.len());
                    avcc = self.search_avcc(mdia_payload);
                    eprintln!("DEBUG: avcC search result: {}", avcc.is_some());
                }
                _ => {}
            }

            pos = payload_end;
        }

        Ok(TrakInfo {
            width,
            height,
            codec,
            sample_count,
            avcc,
        })
    }

    /// Search for avcC box within a data range.
    fn search_avcc(&self, data: &[u8]) -> Option<Vec<u8>> {
        let mut pos = 0;

        // For debugging: show first few bytes
        let preview_len = data.len().min(32);
        let preview: Vec<u8> = data[..preview_len].to_vec();
        eprintln!("  search_avcc: starting, data.len()={}, first 32 bytes: {:02x?}",
            data.len(), preview);

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;

            // Handle size=0 (extends to end of file) - for recursive search, use remaining
            let actual_size = if size == 0 { data.len() - pos } else { size };

            let box_type = &data[pos + 4..pos + 8];
            let box_type_str = String::from_utf8_lossy(box_type);

            eprintln!("  search_avcc: pos={}, box='{}', size={}", pos, box_type_str, actual_size);

            if box_type == b"avcC" {
                // Found avcC box - extract payload (after 8-byte header)
                // size includes header, so payload is from pos+8 to pos+size
                let payload_start = pos + 8;
                let payload_end = pos + actual_size;
                eprintln!("  search_avcc: FOUND avcC! Payload size = {} bytes", payload_end - payload_start);
                if payload_end <= data.len() {
                    return Some(data[payload_start..payload_end].to_vec());
                }
            }

            // Handle stsd specially - it has sample entries, not nested boxes
            if box_type == b"stsd" {
                // stsd payload structure:
                // - 4 bytes: version
                // - 4 bytes: entry_count
                // - Then sample entries (each starts with size + format)
                if actual_size >= 16 {
                    // First entry starts at: pos + 8 (stsd header) + 8 (version + entry_count) = pos + 16
                    // But wait, pos is already within data, and actual_size includes the 8-byte header
                    // So entries start at: pos + 8 (header) + 8 (version/entry_count) = pos + 16
                    let base_offset = pos + 8;  // Skip stsd header to get to payload
                    let mut entry_pos = base_offset + 8;  // Skip version (4) and entry_count (4)

                    eprintln!("  search_avcc: stsd base_offset={}, entry_pos={}", base_offset, entry_pos);

                    while entry_pos + 8 <= (pos + actual_size).min(data.len()) {
                        let entry_size = u32::from_be_bytes([
                            data[entry_pos], data[entry_pos + 1],
                            data[entry_pos + 2], data[entry_pos + 3]
                        ]) as usize;
                        let entry_format = &data[entry_pos + 4..entry_pos + 8];
                        let entry_format_str = String::from_utf8_lossy(entry_format);

                        eprintln!("  search_avcc: stsd entry '{}' size={} at pos={}", entry_format_str, entry_size, entry_pos);

                        // Check if this is an avc1 entry
                        if entry_format == b"avc1" {
                            // avc1 sample entry has fixed structure, then avcC box appears
                            // The avcC box starts at offset 78 from the entry start (typically)
                            // But let's search for it by looking for the 'avcC' pattern

                            let entry_end = (entry_pos + entry_size).min(data.len());

                            eprintln!("  search_avcc: searching for avcC in avc1 entry range {}..{}", entry_pos, entry_end);

                            // Search for avcC pattern starting from offset 70 (skip most of the fixed header)
                            // We don't want to search too early to avoid false matches
                            let search_start = entry_pos + 70;
                            for search_pos in search_start..(entry_end.saturating_sub(8)) {
                                if search_pos + 8 > data.len() {
                                    break;
                                }

                                let potential_type = &data[search_pos + 4..search_pos + 8];
                                if potential_type == b"avcC" {
                                    let avcc_box_size = u32::from_be_bytes([
                                        data[search_pos], data[search_pos + 1],
                                        data[search_pos + 2], data[search_pos + 3]
                                    ]) as usize;

                                    eprintln!("  search_avcc: FOUND avcC at offset {}! size={}", search_pos, avcc_box_size);

                                    let payload_start = search_pos + 8;
                                    let payload_end = (search_pos + avcc_box_size).min(data.len());
                                    eprintln!("  search_avcc: extracting payload {}..{}", payload_start, payload_end);
                                    return Some(data[payload_start..payload_end].to_vec());
                                }
                            }
                        }

                        if entry_size == 0 {
                            break;
                        }
                        entry_pos += entry_size;
                    }
                }
                pos += actual_size;
                continue;
            }

            // Recursively search in container boxes
            if matches!(box_type, b"moov" | b"trak" | b"mdia" | b"minf" | b"stbl" | b"avc1") {
                let payload_start = pos + 8;
                let payload_end = pos + actual_size;
                if payload_end > data.len() {
                    eprintln!("  search_avcc: WARNING box {} size {} exceeds data len {}",
                        box_type_str, payload_end, data.len());
                } else {
                    eprintln!("  search_avcc: recursing into container '{}' payload_len={}",
                        box_type_str, payload_end - payload_start);
                    if let Some(found) = self.search_avcc(&data[payload_start..payload_end]) {
                        return Some(found);
                    }
                }
            }

            // Handle size=1 (64-bit size) and size=0 (extends to end)
            if actual_size == 1 {
                // Skip 64-bit size boxes (not implemented)
                break;
            }
            pos += actual_size;
        }
        None
    }

    /// Parse tkhd box (track header).
    fn parse_tkhd(&self, data: &[u8]) -> ParseResult<(u32, u32)> {
        // data is the payload (after 8-byte header)
        // Version 0: 84 bytes minimum (92 - 8)
        // Version 1: 96 bytes minimum (104 - 8)
        if data.len() < 84 {
            return Err(ParseError::InvalidData(format!("tkhd too short: {} bytes (need at least 84)", data.len())));
        }

        let version = data[0];

        // Width and height offset in payload (after 8-byte header)
        // Offsets in payload:
        //   0:   version/flags (4)
        //   4:   creation_time (4) / 8 for v1
        //   8/12: modification_time (4) / 8 for v1
        //   12/20: track_id (4)
        //   16/24: reserved (4)
        //   20/28: duration (4) / 8 for v1
        //   24/36: reserved (8)
        //   32/44: layer (2), alternate_group (2), volume (2), reserved (2)
        //   40/52: matrix (36)
        //   76/88: width (4)
        //   80/92: height (4)
        let offset = if version == 1 { 88 } else { 76 };

        let width_raw = u32::from_be_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]]);
        let height_raw = u32::from_be_bytes([data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7]]);

        // Convert from 16.16 fixed point
        let width = width_raw >> 16;
        let height = height_raw >> 16;

        Ok((width, height))
    }

    /// Parse mdia box (media).
    fn parse_mdia(&self, data: &[u8]) -> ParseResult<([u8; 4], u32)> {
        let mut pos = 0;

        let mut codec = [0u8; 4];
        let mut sample_count = 1u32;

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
            let payload_start = pos + 8;
            let payload_end = pos + size;

            if payload_end > data.len() {
                break;
            }

            match &box_type {
                b"minf" => {
                    tracing::debug!("Found minf box");
                    if let Ok((c, count)) = self.parse_minf(&data[payload_start..payload_end]) {
                        codec = c;
                        sample_count = count;
                    }
                }
                _ => {}
            }

            pos = payload_end;
        }

        Ok((codec, sample_count))
    }

    /// Parse minf box (media information).
    fn parse_minf(&self, data: &[u8]) -> ParseResult<([u8; 4], u32)> {
        let mut pos = 0;

        let mut codec = [0u8; 4];
        let mut sample_count = 1u32;

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
            let payload_start = pos + 8;
            let payload_end = pos + size;

            if payload_end > data.len() {
                break;
            }

            match &box_type {
                b"stbl" => {
                    tracing::debug!("Found stbl box");
                    if let Ok((c, count)) = self.parse_stbl(&data[payload_start..payload_end]) {
                        codec = c;
                        sample_count = count;
                    }
                }
                _ => {}
            }

            pos = payload_end;
        }

        Ok((codec, sample_count))
    }

    /// Parse stbl box (sample table).
    fn parse_stbl(&self, data: &[u8]) -> ParseResult<([u8; 4], u32)> {
        let mut pos = 0;

        let mut codec = [0u8; 4];
        let mut sample_count = 1u32;

        while pos + 8 <= data.len() {
            let size = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
            let payload_start = pos + 8;
            let payload_end = pos + size;

            if payload_end > data.len() {
                break;
            }

            match &box_type {
                b"stsd" => {
                    tracing::debug!("Found stsd box");
                    codec = self.parse_stsd(&data[payload_start..payload_end])?;
                }
                b"stsz" => {
                    tracing::debug!("Found stsz box");
                    sample_count = self.parse_stsz(&data[payload_start..payload_end])?;
                }
                _ => {}
            }

            pos = payload_end;
        }

        Ok((codec, sample_count))
    }

    /// Parse stsd box (sample description).
    fn parse_stsd(&self, data: &[u8]) -> ParseResult<[u8; 4]> {
        if data.len() < 16 {
            return Err(ParseError::InvalidData("stsd too short".to_string()));
        }

        // Skip version (4) + entry_count (4)
        // First entry: size (4) + format (4)
        let format = [
            data[12],
            data[13],
            data[14],
            data[15],
        ];

        Ok(format)
    }

    /// Parse stsz box (sample size).
    fn parse_stsz(&self, data: &[u8]) -> ParseResult<u32> {
        if data.len() < 12 {
            return Ok(1);
        }

        // Skip version (4)
        // Sample size (4) - if non-zero, all samples have this size
        // Sample count (4)
        let sample_count = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);

        Ok(sample_count)
    }
}

impl Default for Mp4Parser {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience function to parse an MP4 file.
pub fn parse_mp4<R: Read>(reader: &mut R) -> ParseResult<Mp4File> {
    Mp4Parser::new().parse(reader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_creation() {
        let parser = Mp4Parser::new();
        assert_eq!(parser.position, 0);
        assert_eq!(parser.file_size, 0);
    }

    #[test]
    fn test_parser_default() {
        let parser = Mp4Parser::default();
        assert_eq!(parser.position, 0);
    }

    #[test]
    fn test_box_header_read() {
        let mut parser = Mp4Parser::new();
        let data: [u8; 8] = [0, 0, 0, 32, b'f', b't', b'y', b'p'];
        parser.file_size = 100;

        let header = parser.read_box_header(&data).unwrap();
        assert_eq!(header.size, 32);
        assert_eq!(header.box_type, [b'f', b't', b'y', b'p']);
    }
}
