//! Simple encoding example.
//!
//! This example demonstrates basic usage of the AV1 encoder.
//! It creates a simple test pattern, encodes it, and writes the output.

use av1_compressor::{Encoder, EncoderConfig, Frame};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a 128x128 test frame
    // Note: Phase 1 uses 64x64 blocks, so 128x128 = 4 blocks total
    let width = 128u32;
    let height = 128u32;
    let mut frame = Frame::with_dimensions(width, height);

    // Fill with a diagonal gradient pattern for testing
    for y in 0..height {
        for x in 0..width {
            // Create diagonal gradient: brighter along top-left to bottom-right
            let value = ((x + y) / 2) as u8;
            frame.set_y(x, y, value);

            // Add some color variation
            if (x / 8 + y / 8) % 2 == 0 {
                frame.set_u(x / 2, y / 2, 128);
                frame.set_v(x / 2, y / 2, 128);
            } else {
                frame.set_u(x / 2, y / 2, 100);
                frame.set_v(x / 2, y / 2, 150);
            }
        }
    }

    // Configure and create the encoder
    let config = EncoderConfig::builder()
        .dimensions(width, height)
        .bitrate(1_000_000) // 1 Mbps target
        .fps(30, 1)
        .base_qindex(100) // Medium quality
        .build_config()?;

    println!("Creating AV1 encoder with config:");
    println!("  Dimensions: {}x{}", width, height);
    println!("  Bitrate: {} Mbps", config.bitrate / 1_000_000);
    println!("  Keyframe interval: {}", config.keyframe_interval);
    println!("  Base Q index: {}", config.base_qindex);

    // Create encoder
    let mut encoder = Encoder::new(config)?;

    // Encode the frame
    println!("\nEncoding frame...");
    let encoded = encoder.encode_frame(frame)?;

    println!("Encoded successfully!");
    println!("  Frame type: {:?}", encoded.frame_type);
    println!("  Is keyframe: {}", encoded.is_keyframe);
    println!("  Output size: {} bytes", encoded.data.len());

    // Write output to file
    let output_path = "output.obu";
    std::fs::write(output_path, &encoded.data)?;
    println!("\nOutput written to: {}", output_path);

    println!("\nNote: This is a Phase 1 MVP implementation.");
    println!("The output contains basic intra-frame encoding with:");
    println!("  - Uniform 64x64 blocks");
    println!("  - 4 intra prediction modes (DC, V, H, Smooth)");
    println!("  - DCT transform");
    println!("  - Quantization");
    println!("  - Arithmetic entropy coding");

    Ok(())
}
