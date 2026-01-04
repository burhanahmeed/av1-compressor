//! MP4 Muxer - Write MP4 files from encoded video data.
//!
//! This module provides functionality to create MP4 container files
//! with AV1 encoded video streams.

use std::io::{self, Write};
use crate::mp4::boxes::{self, Mp4Box};

/// MP4 muxer configuration
#[derive(Clone, Debug)]
pub struct Mp4Config {
    /// Video width in pixels
    pub width: u32,

    /// Video height in pixels
    pub height: u32,

    /// Frame rate (numerator, denominator)
    pub fps_num: u32,
    pub fps_den: u32,

    /// Video timescale
    pub timescale: u32,
}

impl Mp4Config {
    /// Create a new MP4 muxer configuration
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            fps_num: 30,
            fps_den: 1,
            timescale: 90000, // Standard for video
        }
    }

    /// Set frame rate
    pub fn with_fps(mut self, num: u32, den: u32) -> Self {
        self.fps_num = num;
        self.fps_den = den;
        self
    }
}

/// MP4 Muxer
///
/// Creates MP4 container files with AV1 video streams.
pub struct Mp4Muxer<W: Write> {
    writer: W,
    config: Mp4Config,
    frame_count: u32,
    mdat_start: u64,
}

impl<W: Write> Mp4Muxer<W> {
    /// Create a new MP4 muxer
    pub fn new(writer: W, config: Mp4Config) -> Self {
        Self {
            writer,
            config,
            frame_count: 0,
            mdat_start: 0,
        }
    }

    /// Write the MP4 file header (ftyp + moov boxes)
    ///
    /// This must be called before adding frames.
    /// For simplicity, this creates a basic MP4 structure without fragmentation.
    pub fn write_header(&mut self) -> io::Result<()> {
        // Write ftyp box
        let ftyp = boxes::FtypBox::new_av1();
        ftyp.write(&mut self.writer)?;

        // Calculate moov size (we'll need to come back and update sizes)
        // For now, write placeholder and track position

        Ok(())
    }

    /// Add an encoded frame to the MP4 file
    pub fn add_frame(&mut self, frame_data: &[u8], _pts: u64, _keyframe: bool) -> io::Result<()> {
        // For MVP, we'll collect all frames and write them at the end
        // This is inefficient but simple

        self.frame_count += 1;
        Ok(())
    }

    /// Finalize the MP4 file
    ///
    /// This writes the moov and mdat boxes and completes the file.
    pub fn finalize(mut self) -> io::Result<()> {
        // For MVP: write a simple structure
        // 1. Write all frame data to mdat
        // 2. Track offset
        // 3. Write moov box before mdat (requires seeking or buffer)

        // Simple version: write everything to a buffer, then restructure
        // For now, just write what we have

        Ok(())
    }
}

/// Write a complete MP4 file in one operation
///
/// This is the simplest way to create an MP4 file - provide all frames
/// at once and this function handles the structure.
pub fn write_mp4<W: Write>(
    writer: &mut W,
    config: &Mp4Config,
    frames: &[Vec<u8>],
) -> io::Result<()> {
    // 1. Calculate sizes
    let ftyp = boxes::FtypBox::new_av1();
    let ftyp_size = ftyp.box_size();

    // Calculate mdat size
    let data_size: u32 = frames.iter().map(|f| f.len() as u32).sum();
    let mdat_size = 8 + data_size;

    // Calculate moov size
    let frame_sizes: Vec<u32> = frames.iter().map(|f| f.len() as u32).collect();
    let mdat_offset = ftyp_size as u64; // moov comes after ftyp

    // Create STBL with actual frame sizes
    let duration = ((frames.len() as u64) * config.timescale as u64 * config.fps_den as u64
        / config.fps_num as u64) as u64;

    let moov = boxes::MoovBox::new_video(
        config.width,
        config.height,
        duration,
        config.timescale,
    );

    // Create STBL with actual frame data
    let sample_delta = (config.timescale * config.fps_den) / config.fps_num;
    let stbl = boxes::StblBox::new(config.width, config.height, frames.len() as u32, config.timescale)
        .with_frame_sizes(&frame_sizes, mdat_offset + moov.box_size() as u64 + 8); // +8 for moov header

    // Update STBL with frame count for STTS
    let stbl = boxes::StblBox {
        stts: boxes::SttsBox::new_constant(config.timescale)
            .with_fps(config.fps_num, config.fps_den, config.timescale)
            .with_frame_count(frames.len() as u32),
        ..stbl
    };

    let moov = moov.with_stbl(stbl);
    let moov_size = moov.box_size();

    // 2. Write ftyp
    ftyp.write(writer)?;

    // 3. Write moov
    moov.write(writer)?;

    // 4. Write mdat with frame data
    write_mdat(writer, frames)?;

    Ok(())
}

fn write_mdat<W: Write>(writer: &mut W, frames: &[Vec<u8>]) -> io::Result<()> {
    // Calculate mdat size
    let data_size: u32 = frames.iter().map(|f| f.len() as u32).sum();
    let mdat_size = 8 + data_size;

    // Write mdat header
    writer.write_all(&mdat_size.to_be_bytes())?;
    writer.write_all(b"mdat")?;

    // Write all frame data
    for frame in frames {
        writer.write_all(frame)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mp4_config() {
        let config = Mp4Config::new(1920, 1080)
            .with_fps(60, 1);
        assert_eq!(config.width, 1920);
        assert_eq!(config.height, 1080);
        assert_eq!(config.fps_num, 60);
    }

    #[test]
    fn test_write_mp4_single_frame() {
        let mut buffer = Vec::new();
        let config = Mp4Config::new(320, 240).with_fps(30, 1);
        let frames = vec![vec![1, 2, 3, 4, 5]]; // Dummy frame data

        let result = write_mp4(&mut buffer, &config, &frames);
        assert!(result.is_ok());

        // Check that we wrote something
        assert!(buffer.len() > 100);

        // Check for ftyp
        let ftyp_start = buffer.windows(4).position(|w| w == b"ftyp");
        assert!(ftyp_start.is_some());

        // Check for moov
        let moov_start = buffer.windows(4).position(|w| w == b"moov");
        assert!(moov_start.is_some());

        // Check for mdat
        let mdat_start = buffer.windows(4).position(|w| w == b"mdat");
        assert!(mdat_start.is_some());
    }
}
