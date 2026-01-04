//! Film grain synthesis (for decoder).

use crate::filmgrain::GrainParams;

/// Synthesize film grain on a frame.
///
/// This would be called by the decoder to add grain back.
pub fn synthesize_grain(
    frame: &mut crate::Frame,
    params: &GrainParams,
) -> Result<(), crate::EncoderError> {
    if !params.enabled {
        return Ok(());
    }

    // Generate noise with the given characteristics
    let noise = generate_noise(frame.width, frame.height, params);

    // Apply noise to frame
    apply_noise(frame, &noise, params);

    Ok(())
}

/// Generate noise with the given grain parameters.
fn generate_noise(width: u32, height: u32, params: &GrainParams) -> Vec<i16> {
    let mut noise = vec![0i16; (width * height) as usize];

    // Use the seed for reproducible noise
    let mut rng = seeded_rng(params.seed);

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            // Generate Gaussian-like noise
            let sample = gaussian_noise(&mut rng);
            noise[idx] = sample;
        }
    }

    // Apply temporal correlation (would need previous frame)
    // ...

    noise
}

/// Apply noise to a frame.
fn apply_noise(frame: &mut crate::Frame, noise: &[i16], params: &GrainParams) {
    for y in 0..frame.height {
        for x in 0..frame.width {
            let idx = (y * frame.width + x) as usize;
            let noise_sample = noise.get(idx).copied().unwrap_or(0);

            // Add noise to Y plane
            let y_val = frame.get_y(x, y) as i16;
            let noisy_y = apply_noise_to_sample(y_val, noise_sample, params.strength_y);
            frame.set_y(x, y, noisy_y.clamp(0, 255) as u8);

            // Add noise to U/V planes (lower strength)
            if x % 2 == 0 && y % 2 == 0 {
                let u_val = frame.get_u(x / 2, y / 2) as i16;
                let noisy_u = apply_noise_to_sample(u_val, noise_sample, params.strength_u);
                frame.set_u(x / 2, y / 2, noisy_u.clamp(0, 255) as u8);

                let v_val = frame.get_v(x / 2, y / 2) as i16;
                let noisy_v = apply_noise_to_sample(v_val, noise_sample, params.strength_v);
                frame.set_v(x / 2, y / 2, noisy_v.clamp(0, 255) as u8);
            }
        }
    }
}

/// Apply noise to a single sample.
fn apply_noise_to_sample(sample: i16, noise: i16, strength: u8) -> i16 {
    let scale = strength as i32;
    let scaled_noise = (noise as i32 * scale / 256) as i16;
    sample + scaled_noise
}

/// Generate a simple pseudo-random number generator from a seed.
fn seeded_rng(seed: u64) -> SimpleRng {
    SimpleRng::new(seed)
}

/// Simple PRNG for grain synthesis.
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(1),
        }
    }

    fn next(&mut self) -> u64 {
        // SplitMix64
        self.state = self.state.wrapping_mul(0x9e3779b97f4a7c15);
        let z = self.state;
        let z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

/// Generate Gaussian noise (Box-Muller transform).
fn gaussian_noise(rng: &mut SimpleRng) -> i16 {
    // Use two uniform samples to generate Gaussian
    let u1 = (rng.next() as f64) / (u64::MAX as f64);
    let u2 = (rng.next() as f64) / (u64::MAX as f64);

    // Box-Muller transform
    let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();

    // Scale and clamp
    (z0 * 64.0).clamp(-128.0, 127.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frame;

    #[test]
    fn test_synthesize_grain_disabled() {
        let mut frame = Frame::with_dimensions(1920, 1080);
        let params = GrainParams {
            enabled: false,
            ..Default::default()
        };

        let result = synthesize_grain(&mut frame, &params);
        assert!(result.is_ok());
    }

    #[test]
    fn test_simple_rng() {
        let mut rng = SimpleRng::new(42);
        let n1 = rng.next();
        let n2 = rng.next();
        assert_ne!(n1, n2);
    }

    #[test]
    fn test_gaussian_noise_range() {
        let mut rng = SimpleRng::new(42);
        for _ in 0..1000 {
            let n = gaussian_noise(&mut rng);
            assert!(n >= -128 && n <= 127);
        }
    }
}
