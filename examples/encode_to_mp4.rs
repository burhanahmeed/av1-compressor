//! Encode YUV frames to MP4 with AV1.
//!
//! This example demonstrates the complete pipeline:
//! 1. Read YUV input
//! 2. Encode with AV1
//! 3. Write MP4 output

use std::fs::File;
use std::io::Read;
use av1_compressor::{Encoder, EncoderConfig, Frame};
use av1_compressor::mp4::{Mp4Muxer, Mp4Config};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 5 {
        println!("Usage: {} <input.yuv> <width> <height> <output.mp4>", args[0]);
        println!();
        println!("Example:");
        println!("  {} input.yuv 320 240 output.mp4", args[0]);
        println!();
        println!("To convert video first:");
        println!("  ffmpeg -i input.mp4 -vf \"scale=320:240\" -pix_fmt yuv420p input.yuv");
        std::process::exit(1);
    }

    let input_path = &args[1];
    let width: u32 = args[2].parse()?;
    let height: u32 = args[3].parse()?;
    let output_path = &args[4];

    println!("AV1 to MP4 Encoder");
    println!("  Input: {}", input_path);
    println!("  Dimensions: {}x{}", width, height);
    println!("  Output: {}", output_path);
    println!();

    // Read YUV file
    println!("Reading YUV file...");
    let y_plane_size = (width * height) as usize;
    let uv_plane_size = (width * height / 4) as usize;
    let total_size = y_plane_size + 2 * uv_plane_size;

    let mut yuv_data = vec![0u8; total_size];
    File::open(input_path)?.read_exact(&mut yuv_data)?;

    let y_data = &yuv_data[0..y_plane_size];
    let u_data = &yuv_data[y_plane_size..y_plane_size + uv_plane_size];
    let v_data = &yuv_data[y_plane_size + uv_plane_size..];

    // Create frame
    let frame = Frame::from_yuv_bytes(width, height, y_data, u_data, v_data, width as usize, (width / 2) as usize);

    // Configure encoder
    let config = EncoderConfig::builder()
        .dimensions(width, height)
        .bitrate(5_000_000)
        .fps(30, 1)
        .base_qindex(100)
        .build_config()?;

    println!("Encoding to AV1...");
    let mut encoder = Encoder::new(config)?;
    let encoded = encoder.encode_frame(frame)?;

    println!("  Encoded size: {} bytes", encoded.data.len());

    // Write MP4 file
    println!("Writing MP4 file...");
    let mp4_config = Mp4Config::new(width, height).with_fps(30, 1);

    let mut output_file = File::create(output_path)?;
    let frames = vec![encoded.data];
    av1_compressor::mp4::write_mp4(&mut output_file, &mp4_config, &frames)?;

    println!("  Output written to: {}", output_path);
    println!();
    println!("Note: This is an MVP MP4 muxer. The output may not play in all players.");
    println!("For testing, try: VLC, mpv, or ffmpeg -i {} -f null -", output_path);

    Ok(())
}
