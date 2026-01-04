//! Bitstream writer with efficient bit packing.

/// Bitstream writer.
#[derive(Debug)]
pub struct BitWriter {
    /// Output buffer.
    buffer: Vec<u8>,

    /// Current accumulated bits (up to 64 bits).
    accumulator: u64,

    /// Number of valid bits in accumulator.
    bits_accumulated: u8,
}

impl BitWriter {
    /// Create a new bit writer.
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            accumulator: 0,
            bits_accumulated: 0,
        }
    }

    /// Write bits to the buffer.
    ///
    /// # Panics
    /// Panics if `bits` > 64 or if `value` doesn't fit in `bits` bits.
    pub fn write_bits(&mut self, value: u64, bits: u8) {
        assert!(bits <= 64, "cannot write more than 64 bits at once");
        assert!(
            bits == 64 || value < (1u64 << bits),
            "value {} doesn't fit in {} bits",
            value,
            bits
        );

        if bits == 0 {
            return;
        }

        // Add bits to accumulator
        self.accumulator |= value << self.bits_accumulated;
        self.bits_accumulated += bits;

        // Flush complete bytes
        while self.bits_accumulated >= 8 {
            self.buffer.push((self.accumulator & 0xFF) as u8);
            self.accumulator >>= 8;
            self.bits_accumulated -= 8;
        }
    }

    /// Write a single bit.
    pub fn write_bit(&mut self, bit: bool) {
        self.write_bits(if bit { 1 } else { 0 }, 1);
    }

    /// Write unsigned exponential-Golomb encoded value.
    pub fn write_ue(&mut self, mut value: u32) {
        let mut bits = 0u32;
        let mut temp = value + 1;

        // Count leading zeros in temp
        while temp > 0 {
            temp >>= 1;
            bits += 1;
        }

        // Write zeros
        self.write_bits(0, (bits - 1) as u8);

        // Write value + 1
        self.write_bits((value + 1) as u64, bits as u8);
    }

    /// Write signed exponential-Golomb encoded value.
    pub fn write_se(&mut self, value: i32) {
        if value >= 0 {
            self.write_ue((value * 2) as u32);
        } else {
            self.write_ue((-value * 2 - 1) as u32);
        }
    }

    /// Write bytes directly (byte-aligned).
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        assert!(
            self.bits_accumulated == 0,
            "must be byte-aligned to write bytes"
        );
        self.buffer.extend_from_slice(bytes);
    }

    /// Finalize and return the buffer.
    ///
    /// This pads to byte alignment and returns the buffer.
    pub fn finalize(mut self) -> Vec<u8> {
        // Pad remaining bits with zeros
        if self.bits_accumulated > 0 {
            self.buffer.push((self.accumulator & 0xFF) as u8);
        }

        self.buffer
    }

    /// Get the current size in bits.
    pub fn bit_length(&self) -> usize {
        (self.buffer.len() * 8) + self.bits_accumulated as usize
    }

    /// Get the current size in bytes (rounded up).
    pub fn byte_length(&self) -> usize {
        self.buffer.len() + if self.bits_accumulated > 0 { 1 } else { 0 }
    }

    /// Align to byte boundary.
    pub fn byte_align(&mut self) {
        if self.bits_accumulated > 0 {
            self.bits_accumulated = 0;
            self.accumulator = 0;
        }
    }
}

impl Default for BitWriter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bit_writer_new() {
        let writer = BitWriter::new();
        assert_eq!(writer.buffer.len(), 0);
        assert_eq!(writer.bits_accumulated, 0);
    }

    #[test]
    fn test_write_bit() {
        let mut writer = BitWriter::new();
        writer.write_bit(true);
        writer.write_bit(false);
        writer.write_bit(true);
        writer.byte_align();
        assert_eq!(writer.buffer, vec![0b10100000]);
    }

    #[test]
    fn test_write_bits() {
        let mut writer = BitWriter::new();
        writer.write_bits(0b10101010, 8);
        writer.byte_align();
        assert_eq!(writer.buffer, vec![0b10101010]);
    }

    #[test]
    fn test_write_ue() {
        let mut writer = BitWriter::new();
        writer.write_ue(0);  // 1
        writer.write_ue(1);  // 010
        writer.write_ue(2);  // 011
        writer.byte_align();
        assert!(!writer.buffer.is_empty());
    }

    #[test]
    fn test_write_se() {
        let mut writer = BitWriter::new();
        writer.write_se(0);   // 1
        writer.write_se(1);   // 010
        writer.write_se(-1);  // 001
        writer.byte_align();
        assert!(!writer.buffer.is_empty());
    }
}
