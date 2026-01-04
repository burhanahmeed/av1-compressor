//! Encode a YUV file to AV1.
//!
//! Usage:
//!   cargo run --example encode_yuv -- input.y4m 1920 1080 output.obu
//!
//! Or convert video first:
//!   ffmpeg -i input.mp4 -f yuv4mpegpipe -pix_fmt yuv420p input.y4m

use std::env;
use std::fs::File;
use std::io::Read;
use av1_compressor::{Encoder, EncoderConfig, Frame};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 5 {
        println!("Usage: {} <input.yuv> <width> <height> <output.obu>", args[0]);
        println!();
        println!("Example:");
        println!("  {} input.yuv 1920 1080 output.obu", args[0]);
        println!();
        println!("To convert video to YUV:");
        println!("  ffmpeg -i input.mp4 -pix_fmt yuv420p input.yuv");
        std::process::exit(1);
    }

    let input_path = &args[1];
    let width: u32 = args[2].parse()?;
    let height: u32 = args[3].parse()?;
    let output_path = &args[4];

    println!("AV1 Encoder - YUV Input");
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
    println!("  Read {} bytes", yuv_data.len());

    // Split into planes
    let y_data = &yuv_data[0..y_plane_size];
    let u_data = &yuv_data[y_plane_size..y_plane_size + uv_plane_size];
    let v_data = &yuv_data[y_plane_size + uv_plane_size..];

    // Create frame
    let frame = Frame::from_yuv_bytes(width, height, y_data, u_data, v_data, width as usize, (width / 2) as usize);

    // Configure encoder
    let config = EncoderConfig::builder()
        .dimensions(width, height)
        .bitrate(5_000_000) // 5 Mbps
        .fps(30, 1)
        .base_qindex(100)
        .build_config()?;

    println!("\nCreating encoder...");
    let mut encoder = Encoder::new(config)?;

    println!("Encoding frame (this may take a while for large frames)...");
    let encoded = encoder.encode_frame(frame)?;

    println!("Encoded successfully!");
    println!("  Frame type: {:?}", encoded.frame_type);
    println!("  Output size: {} bytes", encoded.data.len());

    // Write output
    std::fs::write(output_path, &encoded.data)?;
    println!("\nOutput written to: {}", output_path);
    println!();
    println!("To decode with aomdec (if available):");
    println!("  aomdec --output decoded.y4m {} --y4m", output_path);

    Ok(())
}
