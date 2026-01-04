//! Bit reader for H.264 bitstream parsing.
//!
//! H.264 uses exp-Golomb coding and variable-length codes.

use super::H264Result;

/// Bit reader for H.264 bitstream.
#[derive(Clone, Debug)]
pub struct BitReader<'a> {
    /// Data buffer
    data: &'a [u8],

    /// Current byte position
    byte_pos: usize,

    /// Current bit position (0-7, 0 = MSB)
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    /// Create a new bit reader.
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    /// Read a single bit.
    pub fn read_bit(&mut self) -> H264Result<bool> {
        if self.byte_pos >= self.data.len() {
            return Ok(false); // Return 0 for padding
        }

        let bit = (self.data[self.byte_pos] >> (7 - self.bit_pos)) & 1;
        self.advance_bit();
        Ok(bit != 0)
    }

    /// Read n bits.
    pub fn read_bits(&mut self, n: u8) -> H264Result<u32> {
        let mut result = 0u32;
        for _ in 0..n {
            result = (result << 1) | self.read_bit()? as u32;
        }
        Ok(result)
    }

    /// Read an unsigned exp-Golomb code.
    pub fn read_ue(&mut self) -> H264Result<u32> {
        let mut zero_count = 0u8;

        // Count leading zeros (until we read a 1)
        while !self.read_bit()? {
            zero_count += 1;
            if zero_count > 32 {
                return Err(super::H264Error::InvalidBitstream(
                    "Invalid exp-Golomb code".to_string(),
                ));
            }
        }

        // Read the value bits
        if zero_count == 0 {
            return Ok(0);
        }

        let mut value = 0u32;
        for _ in 0..zero_count {
            value = (value << 1) | self.read_bit()? as u32;
        }

        Ok((1 << zero_count) - 1 + value)
    }

    /// Read a signed exp-Golomb code.
    pub fn read_se(&mut self) -> H264Result<i32> {
        let ue = self.read_ue()?;
        if ue == 0 {
            return Ok(0);
        }

        let positive = ue % 2 == 1;
        let value = (ue / 2) as i32;
        Ok(if positive { value } else { -value })
    }

    /// Check if we're at a byte boundary.
    pub fn aligned(&self) -> bool {
        self.bit_pos == 0
    }

    /// Align to next byte boundary.
    pub fn byte_align(&mut self) {
        if self.bit_pos != 0 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
    }

    /// Get remaining bytes.
    pub fn remaining_bytes(&self) -> usize {
        self.data.len().saturating_sub(self.byte_pos)
    }

    /// Get current position.
    pub fn position(&self) -> usize {
        self.byte_pos
    }

    /// Advance to next byte (rbsp trailing bits).
    pub fn next_byte(&mut self) {
        self.bit_pos = 0;
        self.byte_pos += 1;
    }

    /// Peek at next byte without advancing.
    pub fn peek_byte(&self) -> Option<u8> {
        if self.byte_pos < self.data.len() {
            Some(self.data[self.byte_pos])
        } else {
            None
        }
    }

    /// Internal: advance by one bit
    #[inline]
    fn advance_bit(&mut self) {
        self.bit_pos += 1;
        if self.bit_pos >= 8 {
            self.bit_pos = 0;
            self.byte_pos += 1;
        }
    }

    /// Read me (more_exp_golomb) - used in CAVLC
    pub fn read_me(&mut self) -> H264Result<u32> {
        let mut code_num = 0u32;
        let mut bit = false;

        // Count leading zeros
        loop {
            bit = self.read_bit()?;
            if !bit {
                break;
            }
            code_num += 1;
        }

        // Read remaining bits
        if code_num > 0 {
            let mut info = 0u32;
            for _ in 0..code_num {
                info = (info << 1) | self.read_bit()? as u32;
            }
            code_num = (1 << code_num) - 1 + info;
        }

        Ok(code_num)
    }

    /// Read te (truncated exp-Golomb)
    pub fn read_te(&mut self, range: u32) -> H264Result<u32> {
        if range == 1 {
            Ok(self.read_bit()? as u32)
        } else {
            self.read_ue()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_bit() {
        let data = [0b10110010];
        let mut reader = BitReader::new(&data);

        assert_eq!(reader.read_bit().unwrap(), true);  // 1
        assert_eq!(reader.read_bit().unwrap(), false); // 0
        assert_eq!(reader.read_bit().unwrap(), true);  // 1
        assert_eq!(reader.read_bit().unwrap(), true);  // 1
        assert_eq!(reader.read_bit().unwrap(), false); // 0
        assert_eq!(reader.read_bit().unwrap(), false); // 0
        assert_eq!(reader.read_bit().unwrap(), true);  // 1
        assert_eq!(reader.read_bit().unwrap(), false); // 0
    }

    #[test]
    fn test_read_bits() {
        let data = [0b10110010, 0b11001010];
        let mut reader = BitReader::new(&data);

        assert_eq!(reader.read_bits(4).unwrap(), 0b1011);
        assert_eq!(reader.read_bits(8).unwrap(), 0b00101100);
        assert_eq!(reader.read_bits(4).unwrap(), 0b1010);
    }

    #[test]
    fn test_read_ue() {
        // ue(v) = 0 -> 1
        let data = [0b10000000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_ue().unwrap(), 0);

        // ue(v) = 1 -> 010
        let data = [0b01000000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_ue().unwrap(), 1);

        // ue(v) = 2 -> 011
        let data = [0b01100000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_ue().unwrap(), 2);

        // ue(v) = 3 -> 00100
        let data = [0b00100000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_ue().unwrap(), 3);
    }

    #[test]
    fn test_read_se() {
        // se(v) = 0 -> 1
        let data = [0b10000000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_se().unwrap(), 0);

        // se(v) = 1 -> 010
        let data = [0b01000000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_se().unwrap(), 1);

        // se(v) = -1 -> 011
        let data = [0b01100000];
        let mut reader = BitReader::new(&data);
        assert_eq!(reader.read_se().unwrap(), -1);
    }
}
