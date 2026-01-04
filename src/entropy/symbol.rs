//! Symbol types and frequency tracking.

/// A symbol to be encoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Symbol {
    /// Binary symbol (bit).
    Bit(bool),

    /// Unsigned integer with exponential-Golomb coding.
    UExpGolomb(u32),

    /// Signed integer with exponential-Golomb coding.
    SExpGolomb(i32),

    /// Multi-symbol with CDF.
    Multi(u32),
}

/// Symbol frequency tracking for adaptive coding.
#[derive(Clone, Debug)]
pub struct SymbolFreq {
    /// Symbol values.
    symbols: Vec<u32>,

    /// Frequency counts.
    counts: Vec<u32>,

    /// Total count.
    total: u64,
}

impl SymbolFreq {
    /// Create a new frequency table for n symbols.
    pub fn new(num_symbols: usize) -> Self {
        Self {
            symbols: (0..num_symbols as u32).collect(),
            counts: vec![1; num_symbols],
            total: num_symbols as u64,
        }
    }

    /// Get the frequency of a symbol.
    pub fn frequency(&self, symbol: u32) -> u32 {
        self.symbols
            .iter()
            .position(|&s| s == symbol)
            .and_then(|idx| self.counts.get(idx).copied())
            .unwrap_or(0)
    }

    /// Update frequency for a symbol.
    pub fn update(&mut self, symbol: u32) {
        if let Some(idx) = self.symbols.iter().position(|&s| s == symbol) {
            self.counts[idx] += 1;
            self.total += 1;
        }
    }

    /// Get the probability of a symbol.
    pub fn probability(&self, symbol: u32) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        self.frequency(symbol) as f64 / self.total as f64
    }

    /// Rescale counts to prevent overflow.
    pub fn rescale(&mut self) {
        for count in &mut self.counts {
            *count = (*count).max(1) / 2;
        }
        self.total = self.counts.iter().map(|&c| c as u64).sum();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_symbol_freq_new() {
        let freq = SymbolFreq::new(4);
        assert_eq!(freq.symbols, vec![0, 1, 2, 3]);
        assert_eq!(freq.counts, vec![1, 1, 1, 1]);
    }

    #[test]
    fn test_symbol_freq_update() {
        let mut freq = SymbolFreq::new(4);
        freq.update(2);
        assert_eq!(freq.frequency(2), 2);
        assert_eq!(freq.total, 5);
    }

    #[test]
    fn test_symbol_freq_probability() {
        let mut freq = SymbolFreq::new(2);
        freq.update(0);
        let p = freq.probability(0);
        assert!((p - 0.4).abs() < 0.01); // 2/5
    }
}
