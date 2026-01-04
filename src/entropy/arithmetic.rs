//! Multi-symbol arithmetic coding.

/// Arithmetic encoder with multi-symbol support.
#[derive(Debug)]
pub struct ArithmeticEncoder {
    /// Low bound of the current range.
    low: u32,

    /// High bound of the current range.
    high: u32,

    /// Output buffer.
    buffer: Vec<u8>,

    /// Pending output (for carry propagation).
    pending: usize,

    /// Pending carry.
    carry: u8,
}

impl ArithmeticEncoder {
    /// Create a new arithmetic encoder.
    pub fn new() -> Self {
        Self {
            low: 0,
            high: 0xFFFF,
            buffer: Vec::new(),
            pending: 0,
            carry: 0,
        }
    }

    /// Encode a symbol using a CDF table.
    ///
    /// The CDF table contains cumulative probabilities, where:
    /// - cdf[0] = 0
    /// - cdf[i] = sum of probabilities for symbols 0..i
    /// - cdf[n] = total (usually 32768 for 16-bit precision)
    pub fn encode_symbol(&mut self, symbol: u32, cdf: &CdfTable) {
        // Get the range for this symbol
        let sym_low = if symbol == 0 { 0 } else { cdf.values[(symbol - 1) as usize] as u32 };
        let sym_high = cdf.values[symbol as usize] as u32;
        let total = cdf.values[cdf.values.len() - 1] as u32;

        // Calculate new range
        let range = (self.high - self.low + 1) as u64;
        let new_low = self.low as u64 + (range * sym_low as u64 / total as u64);
        let new_high = self.low as u64 + (range * sym_high as u64 / total as u64) - 1;

        self.low = new_low as u32;
        self.high = new_high as u32;

        // Normalize and output bits
        while (self.high ^ self.low) < 0x10000 || (self.low >= 0x8000 && self.high >= 0x8000) {
            if self.high < 0x8000 {
                self.output_plus_follow(false);
            } else if self.low >= 0x8000 {
                self.output_plus_follow(true);
            } else {
                self.pending += 1;
            }

            self.low = (self.low << 8) & 0xFFFF;
            self.high = ((self.high << 8) | 0xFF) & 0xFFFF;
        }
    }

    /// Encode a single bit.
    pub fn encode_bit(&mut self, bit: bool) {
        let cdf = if bit { CdfTable::bit_one() } else { CdfTable::bit_zero() };
        self.encode_symbol(0, &cdf);
    }

    /// Finalize encoding and return the output buffer.
    pub fn finalize(mut self) -> Vec<u8> {
        // Output remaining bits
        self.output_plus_follow((self.low >> 15) != 0);
        self.low = (self.low << 8) & 0xFFFF;
        self.output_plus_follow((self.low >> 15) != 0);

        self.buffer
    }

    /// Output a bit with pending carry propagation.
    fn output_plus_follow(&mut self, bit: bool) {
        let b = if bit { 1 } else { 0 };

        self.buffer.push((self.carry + b) as u8);
        self.carry = 0;

        for _ in 0..self.pending {
            self.buffer.push(((!0) * b) as u8);
        }
        self.pending = 0;
    }
}

impl Default for ArithmeticEncoder {
    fn default() -> Self {
        Self::new()
    }
}

/// CDF (Cumulative Distribution Function) table.
#[derive(Clone, Debug)]
pub struct CdfTable {
    /// CDF values (cumulative probabilities).
    pub values: Vec<u16>,
}

impl CdfTable {
    /// Create a uniform distribution over n symbols.
    pub fn uniform(n: u32) -> Self {
        let total = 32768u16; // 16-bit precision

        // Handle edge case where n is very large
        let n = if n == 0 { 1 } else { n.min(32768) };
        let step = if n <= total as u32 {
            total / n as u16
        } else {
            1 // Minimum step of 1
        };

        let mut values = Vec::with_capacity((n + 1) as usize);
        let mut cum = 0u16;
        for _ in 0..n {
            values.push(cum);
            cum = cum.saturating_add(step);
        }
        values.push(total);

        Self { values }
    }

    /// CDF for bit = 0 (50% probability).
    pub fn bit_zero() -> Self {
        Self {
            values: vec![0, 16384, 32768],
        }
    }

    /// CDF for bit = 1 (50% probability).
    pub fn bit_one() -> Self {
        Self {
            values: vec![0, 16384, 32768],
        }
    }

    /// CDF for run-length encoding (exponential distribution).
    pub fn run_length() -> Self {
        // Higher probability for short runs
        Self {
            values: vec![0, 16384, 24576, 28672, 30720, 31744, 32256, 32512, 32768],
        }
    }

    /// CDF for coefficient levels (Laplace-like distribution).
    pub fn coef_level() -> Self {
        // Higher probability for small levels
        Self {
            values: vec![
                0, 16384, 24576, 27648, 29184, 29952, 30336, 30528, 32768,
            ],
        }
    }

    /// Update CDF based on encoded symbol.
    pub fn update(&mut self, symbol: u32) {
        // Simple adaptation: slightly increase probability of seen symbol
        let idx = symbol as usize;
        if idx < self.values.len() - 1 {
            let rate = 8; // Adaptation rate
            let diff = if idx == 0 {
                self.values[1]
            } else {
                self.values[idx + 1] - self.values[idx]
            };

            if diff > 4 {
                // Shift probability mass toward the symbol
                for i in idx..self.values.len() - 1 {
                    self.values[i] = self.values[i].saturating_sub(1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_arithmetic_encoder_new() {
        let enc = ArithmeticEncoder::new();
        assert_eq!(enc.low, 0);
        assert_eq!(enc.high, 0xFFFF);
    }

    #[test]
    fn test_cdf_uniform() {
        let cdf = CdfTable::uniform(4);
        assert_eq!(cdf.values, vec![0, 8192, 16384, 24576, 32768]);
    }

    #[test]
    fn test_encode_bit() {
        let mut enc = ArithmeticEncoder::new();
        enc.encode_bit(false);
        enc.encode_bit(true);
        let output = enc.finalize();
        assert!(!output.is_empty());
    }
}
