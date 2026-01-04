//! Context models for adaptive probability estimation.

/// Context model for tracking symbol statistics.
#[derive(Clone, Debug)]
pub struct ContextModel {
    /// Symbol counts.
    counts: Vec<u32>,

    /// Total count.
    total: u32,
}

impl ContextModel {
    /// Create a new context model with n symbols.
    pub fn new(num_symbols: usize) -> Self {
        Self {
            counts: vec![1; num_symbols], // Start with count of 1 (Laplace smoothing)
            total: num_symbols as u32,
        }
    }

    /// Get the probability of a symbol.
    pub fn probability(&self, symbol: usize) -> f64 {
        if self.total == 0 {
            return 1.0 / self.counts.len() as f64;
        }
        self.counts.get(symbol).copied().unwrap_or(0) as f64 / self.total as f64
    }

    /// Get the CDF (cumulative distribution function).
    pub fn cdf(&self) -> Vec<u16> {
        let mut result = vec![0u16; self.counts.len() + 1];
        let mut cum = 0u32;

        for (i, &count) in self.counts.iter().enumerate() {
            cum += count;
            // Scale to 16-bit precision
            result[i + 1] = ((cum as u64 * 32768) / self.total as u64) as u16;
        }

        result
    }

    /// Update the model with a new symbol.
    pub fn update(&mut self, symbol: usize) {
        if symbol < self.counts.len() {
            self.counts[symbol] += 1;
            self.total += 1;

            // Periodically rescale to prevent overflow
            if self.total > 32000 {
                self.rescale();
            }
        }
    }

    /// Rescale counts (divide by 2) to prevent overflow.
    fn rescale(&mut self) {
        for count in &mut self.counts {
            *count = (*count).max(1) / 2 + 1;
        }
        self.total = self.counts.iter().sum();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_model_new() {
        let ctx = ContextModel::new(4);
        assert_eq!(ctx.counts, vec![1, 1, 1, 1]);
        assert_eq!(ctx.total, 4);
    }

    #[test]
    fn test_context_model_update() {
        let mut ctx = ContextModel::new(4);
        ctx.update(2);
        assert_eq!(ctx.counts[2], 2);
        assert_eq!(ctx.total, 5);
    }

    #[test]
    fn test_context_model_probability() {
        let mut ctx = ContextModel::new(2);
        ctx.update(0);
        ctx.update(0);
        ctx.update(1);

        let p0 = ctx.probability(0);
        let p1 = ctx.probability(1);
        assert!(p0 > p1);
        assert!((p0 + p1 - 1.0).abs() < 0.001);
    }
}
