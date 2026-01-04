//! MP4 to MP4 Transcoder
//!
//! Complete pipeline: Read MP4 → Decode H.264 → Encode AV1 → Write MP4
//!
//! Usage:
//!   cargo run --example transcode_mp4 <input.mp4> <output.mp4>
//!
//! Note: This currently works with I-frame only videos (baseline profile).

use std::fs::File;
use std::io::Read;
use av1_compressor::{Encoder, EncoderConfig, Frame};
use av1_compressor::mp4::{parse_mp4, Mp4Config, write_mp4};
use av1_compressor::h264::H264Decoder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 3 {
        println!("MP4 to MP4 Transcoder (H.264 → AV1)");
        println!();
        println!("Usage: {} <input.mp4> <output.mp4>", args[0]);
        println!();
        println!("Current limitations:");
        println!("  - Only decodes I-frames (baseline profile)");
        println!("  - Single frame per video");
        println!("  - No audio support");
        println!();
        println!("For testing with I-frame videos:");
        println!("  ffmpeg -i input.mp4 -vframes 1 -g 1 test_i_frame.mp4");
        println!("  {} test_i_frame.mp4 output.mp4", args[0]);
        std::process::exit(1);
    }

    let input_path = &args[1];
    let output_path = &args[2];

    println!("MP4 to MP4 Transcoder");
    println!("  Input: {}", input_path);
    println!("  Output: {}", output_path);
    println!();

    // Step 1: Read and parse input MP4
    println!("Step 1: Parsing input MP4...");
    let mut input_file = File::open(input_path)?;
    let mut input_data = Vec::new();
    input_file.read_to_end(&mut input_data)?;

    let mp4_file = parse_mp4(&mut input_data.as_slice())?;
    println!("  Codec: {:?}", mp4_file.metadata.codec);
    println!("  Dimensions: {}x{}", mp4_file.metadata.width, mp4_file.metadata.height);
    println!("  Frame count: {}", mp4_file.metadata.frame_count);
    println!("  Video data size: {} bytes", mp4_file.video_data.len());

    // Step 2: Decode H.264 to YUV frame
    println!();
    println!("Step 2: Decoding H.264...");
    let mut decoder = H264Decoder::new();
    let decoded_frames = decoder.decode(&mp4_file.video_data)?;

    if decoded_frames.is_empty() {
        println!("  No frames decoded (might need I-frame only video)");
        println!("  Try: ffmpeg -i input.mp4 -vframes 1 -g 1 test.mp4");
        return Ok(());
    }

    println!("  Decoded {} frame(s)", decoded_frames.len());

    // Convert first decoded frame to Frame
    let decoded_frame = &decoded_frames[0];
    let frame = decoded_frame.to_frame();
    let width = frame.width;
    let height = frame.height;
    println!("  Frame size: {}x{}", width, height);

    // Step 3: Encode YUV to AV1
    println!();
    println!("Step 3: Encoding to AV1...");

    let config = EncoderConfig::builder()
        .dimensions(width, height)
        .bitrate(5_000_000)
        .fps(30, 1)
        .base_qindex(100)
        .build_config()?;

    let mut encoder = Encoder::new(config)?;
    let encoded = encoder.encode_frame(frame)?;

    println!("  Encoded size: {} bytes", encoded.data.len());

    // Step 4: Write output MP4
    println!();
    println!("Step 4: Writing output MP4...");
    let mp4_config = Mp4Config::new(width, height).with_fps(30, 1);

    let mut output_file = File::create(output_path)?;
    let frames = vec![encoded.data];
    write_mp4(&mut output_file, &mp4_config, &frames)?;

    println!("  Output written to: {}", output_path);
    println!();
    println!("Done! You can play the output with:");
    println!("  ffplay {}", output_path);
    println!("  mpv {}", output_path);
    println!("  vlc {}", output_path);

    Ok(())
}
