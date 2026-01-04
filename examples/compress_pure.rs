//! Pure Rust MP4 Compressor (No FFmpeg)
//!
//! Complete from-scratch implementation:
//! - MP4 parsing (your code)
//! - H.264 decoding with P-frames (your code)
//! - AV1 encoding (your code)
//! - MP4 muxing (your code)
//!
//! Usage:
//!   cargo run --release --example compress_pure <input.mp4> <output.mp4> [quality]

use std::fs::File;
use std::io::Read;
use av1_compressor::{Encoder, EncoderConfig, Frame};
use av1_compressor::mp4::{parse_mp4, Mp4Config, write_mp4};
use av1_compressor::h264::H264Decoder;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 3 {
        println!("╔════════════════════════════════════════╗");
        println!("║   Pure Rust MP4 Compressor (From Scratch) ║");
        println!("╚════════════════════════════════════════╝");
        println!();
        println!("Usage: {} <input.mp4> <output.mp4> [quality]", args[0]);
        println!();
        println!("Pure Rust Implementation:");
        println!("  ✅ MP4 parsing (your mp4 module)");
        println!("  ✅ H.264 decoding I+P frames (your h264 module)");
        println!("  ✅ AV1 encoding (your encoder)");
        println!("  ✅ MP4 muxing (your mp4 module)");
        println!();
        println!("Quality: 1-100 (default: 50, higher = better)");
        println!();
        println!("Example:");
        println!("  {} video.mp4 compressed.mp4 30", args[0]);
        std::process::exit(1);
    }

    let input_path = &args[1];
    let output_path = &args[2];
    let quality: u32 = if args.len() > 3 { args[3].parse().unwrap_or(50) } else { 50 };
    let quality = quality.clamp(1, 100);
    let base_qindex: u8 = (200 - (quality * 2)) as u8;

    println!("╔════════════════════════════════════════╗");
    println!("║   Pure Rust MP4 Compressor (From Scratch) ║");
    println!("╚════════════════════════════════════════╝");
    println!();
    println!("Input:  {}", input_path);
    println!("Output: {}", output_path);
    println!("Quality: {}/100", quality);
    println!();

    // Step 1: Parse MP4 file (your pure Rust parser)
    println!("Step 1: Parsing MP4 file...");
    let mut input_file = File::open(input_path)?;
    let mut input_data = Vec::new();
    input_file.read_to_end(&mut input_data)?;

    let mp4_file = parse_mp4(&mut input_data.as_slice())?;
    println!("  ✓ Codec: {:?}", mp4_file.metadata.codec);
    println!("  ✓ Dimensions: {}x{}", mp4_file.metadata.width, mp4_file.metadata.height);
    println!("  ✓ FPS: {}/{}", mp4_file.metadata.fps_num, mp4_file.metadata.fps_den);
    println!("  ✓ Video data: {} bytes", mp4_file.video_data.len());

    // Check if codec is supported
    let codec_str = format!("{:?}", mp4_file.metadata.codec);
    if !codec_str.contains("avc1") && !codec_str.contains("H264") {
        println!();
        println!("⚠ Warning: Codec {} may not be fully supported", codec_str);
        println!("  Best results with H.264/AVC videos");
    }

    // Step 2: Decode H.264 to frames (your pure Rust decoder)
    println!();
    println!("Step 2: Decoding H.264 (I+P frames)...");

    // First, try to parse NAL units to see what we have
    use av1_compressor::h264::nal::NalUnit;
    // MP4 files use AVCC format (length-prefixed), not Annex B (start codes)
    let nal_units = NalUnit::parse_from_avcc(&mp4_file.video_data);
    println!("  Found {} NAL units:", nal_units.len());

    for (i, nal) in nal_units.iter().enumerate() {
        println!("    {}: {:?}", i, nal.header.nal_unit_type);
    }

    let mut decoder = H264Decoder::new();

    // Check if we have SPS/PPS NAL units in the stream
    let has_sps = nal_units.iter().any(|n| matches!(n.header.nal_unit_type, av1_compressor::h264::nal::NalType::Sps));
    let has_pps = nal_units.iter().any(|n| matches!(n.header.nal_unit_type, av1_compressor::h264::nal::NalType::Pps));

    if !has_sps || !has_pps {
        // MP4 files typically store SPS/PPS in avcC box, not in video stream
        // For now, inject minimal SPS/PPS based on video dimensions
        println!("  Note: No SPS/PPS in video stream (typical for MP4)");
        println!("  Creating minimal SPS/PPS from video metadata...");

        // Create minimal SPS (simplified - just enough for basic decoding)
        // Profile: Baseline (66), Level: 4.0
        // This is a placeholder - real SPS parsing from avcC would be better
        let width = mp4_file.metadata.width;
        let height = mp4_file.metadata.height;

        // For now, skip frames that require SPS/PPS but aren't available
        // In a complete implementation, we'd extract avcC from the MP4
        println!("  Video dimensions: {}x{}", width, height);
        println!("  Note: Full avcC extraction not yet implemented");
        println!("  For testing, we'll process slices that don't require SPS/PPS...");

        // Try to find SPS/PPS from avcC if available
        if let Some(ref avcc) = mp4_file.avcc {
            println!("  Found avcC configuration with {} SPS and {} PPS",
                avcc.num_sps, avcc.num_pps);

            // Preload SPS (avcC already stores data without NAL header)
            for sps_data in &avcc.sps {
                match decoder.preload_sps(sps_data) {
                    Ok(_) => {
                        println!("  ✓ SPS loaded successfully");
                        // Print SPS info
                        if let Some(sps) = decoder.get_sps_info() {
                            println!("    Profile: {}, Level: {}", sps.profile_idc, sps.level_idc);
                            println!("    SPS Dimensions: {}x{} ({}x{} MBs)",
                                sps.width, sps.height, sps.pic_width_in_mbs, sps.mb_rows());
                        }
                    }
                    Err(e) => println!("  Warning: Failed to preload SPS: {}", e),
                }
            }

            // Override SPS dimensions with MP4 metadata dimensions if they differ significantly
            // The avcC SPS may not match the actual video dimensions
            let mp4_width = mp4_file.metadata.width;
            let mp4_height = mp4_file.metadata.height;
            decoder.override_dimensions(mp4_width, mp4_height);
            println!("    Using MP4 dimensions: {}x{}", mp4_width, mp4_height);

            // Preload PPS (avcC already stores data without NAL header)
            for pps_data in &avcc.pps {
                match decoder.preload_pps(pps_data) {
                    Ok(_) => {
                        println!("  ✓ PPS loaded successfully");
                        // Print PPS info
                        if let Some(pps) = decoder.get_pps_info() {
                            println!("    CABAC: {}", pps.entropy_coding_mode_flag);
                            println!("    Transform 8x8: {}", pps.transform_8x8_mode_flag);
                        }
                    }
                    Err(e) => println!("  Warning: Failed to preload PPS: {}", e),
                }
            }
        }
    }

    // Process all NAL units (SPS/PPS will be stored, slices will be decoded)
    let mut all_decoded = Vec::new();
    for nal in &nal_units {
        match decoder.decode_nal_unit(nal) {
            Ok(Some(frame)) => {
                println!("    ✓ Decoded frame: {}x{}", frame.width, frame.height);
                all_decoded.push(frame);
            }
            Ok(None) => {
                // Non-slice NAL (SPS/PPS/etc) - already processed
            }
            Err(e) => {
                println!("    ✗ Error decoding {:?}: {}", nal.header.nal_unit_type, e);
            }
        }
    }

    if all_decoded.is_empty() {
        println!("  ✗ No frames decoded");
        println!();
        println!("This usually means:");
        println!("  1. Video uses CABAC entropy coding (not CAVLC)");
        println!("  2. Video has B-frames (only I/P supported)");
        println!("  3. Video uses 8x8 transforms (not supported)");
        println!();
        println!("Try re-encoding your video with FFmpeg:");
        println!("  ffmpeg -i input.mp4 -c:v libx264 -preset slow -crf 23");
        println!("        -x264opts 'cabac=0:ref=1:8x8dct=0:scenecut=0'");
        println!("        -g 30 -keyint 30 test_i_p_frames.mp4");
        return Ok(());
    }

    println!("  ✓ Decoded {} frame(s)", all_decoded.len());

    // Step 3: Encode to AV1 (your pure Rust encoder)
    println!();
    println!("Step 3: Encoding to AV1...");
    let config = EncoderConfig::builder()
        .dimensions(mp4_file.metadata.width, mp4_file.metadata.height)
        .fps(mp4_file.metadata.fps_num, mp4_file.metadata.fps_den)
        .base_qindex(base_qindex)
        .build_config()?;

    let mut encoder = Encoder::new(config)?;
    let mut encoded_frames = Vec::new();
    let mut total_input = 0u64;
    let mut total_output = 0u64;

    for (i, decoded_frame) in all_decoded.iter().enumerate() {
        let frame = decoded_frame.to_frame();
        let encoded = encoder.encode_frame(frame)?;

        let input_size = (mp4_file.metadata.width * mp4_file.metadata.height * 3 / 2) as u64;
        total_input += input_size;
        total_output += encoded.data.len() as u64;
        encoded_frames.push(encoded.data.clone());

        if all_decoded.len() <= 5 || i % 10 == 0 {
            println!("  Frame {}/{}: {:.1}% → {:.1}%",
                i + 1,
                all_decoded.len(),
                100.0,
                (encoded.data.len() as f64 / input_size as f64) * 100.0
            );
        }
    }

    // Step 4: Write MP4 (your pure Rust muxer)
    println!();
    println!("Step 4: Writing MP4 file...");
    let mp4_config = Mp4Config::new(mp4_file.metadata.width, mp4_file.metadata.height)
        .with_fps(mp4_file.metadata.fps_num, mp4_file.metadata.fps_den);

    let mut output_file = File::create(output_path)?;
    write_mp4(&mut output_file, &mp4_config, &encoded_frames)?;

    // Calculate compression
    let ratio = total_input as f64 / total_output.max(1) as f64;
    let savings = ((total_input as f64 - total_output as f64) / total_input as f64) * 100.0;

    println!();
    println!("╔════════════════════════════════════════╗");
    println!("║         Compression Complete            ║");
    println!("╚════════════════════════════════════════╝");
    println!();
    println!("Input:  {:.2} MB", total_input as f64 / 1024.0 / 1024.0);
    println!("Output: {:.2} MB", total_output as f64 / 1024.0 / 1024.0);
    println!("Ratio:  {:.2}:1", ratio);
    println!("Savings: {:.1}%", savings);
    println!();
    println!("✓ Output: {}", output_path);
    println!();
    println!("Play with:");
    println!("  ffplay {}", output_path);
    println!("  mpv {}", output_path);
    println!("  vlc {}", output_path);
    println!();
    println!("Check codec info:");
    println!("  ffmpeg -i {}", output_path);

    Ok(())
}
