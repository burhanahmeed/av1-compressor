//! Tile worker implementation.

use crate::{Frame, EncoderError};

/// A tile encoding job.
#[derive(Clone, Debug)]
pub struct TileJob {
    /// Tile to encode.
    pub tile: super::Tile,

    /// Input frame.
    pub frame: Frame,
}

impl TileJob {
    /// Create a new tile job.
    pub fn new(tile: super::Tile, frame: Frame) -> Self {
        Self { tile, frame }
    }

    /// Process this job.
    pub fn process(self) -> Result<super::EncodedTile, EncoderError> {
        // Placeholder: actual tile encoding
        Ok(super::EncodedTile {
            tile_col: self.tile.col,
            tile_row: self.tile.row,
            data: vec![],
        })
    }
}

/// Tile worker thread.
pub struct TileWorker {
    /// Worker index.
    index: usize,

    /// Pending jobs.
    jobs: Vec<TileJob>,

    /// Completed tiles.
    results: Vec<super::EncodedTile>,
}

impl TileWorker {
    /// Create a new tile worker.
    pub fn new(index: usize) -> Self {
        Self {
            index,
            jobs: Vec::new(),
            results: Vec::new(),
        }
    }

    /// Add a job to this worker.
    pub fn add_job(&mut self, job: TileJob) {
        self.jobs.push(job);
    }

    /// Process all pending jobs.
    pub fn process_jobs(&mut self) -> Result<(), EncoderError> {
        for job in self.jobs.drain(..) {
            let result = job.process()?;
            self.results.push(result);
        }
        Ok(())
    }

    /// Get completed results.
    pub fn take_results(&mut self) -> Vec<super::EncodedTile> {
        std::mem::take(&mut self.results)
    }

    /// Get the number of pending jobs.
    pub fn pending_count(&self) -> usize {
        self.jobs.len()
    }

    /// Get the worker index.
    pub fn index(&self) -> usize {
        self.index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_worker_new() {
        let worker = TileWorker::new(0);
        assert_eq!(worker.index(), 0);
        assert_eq!(worker.pending_count(), 0);
    }

    #[test]
    fn test_tile_worker_add_job() {
        let mut worker = TileWorker::new(0);

        let config = crate::EncoderConfig::default();
        let frame = Frame::with_dimensions(1920, 1080);

        let tile = super::super::Tile {
            x: 0,
            y: 0,
            width: 960,
            height: 540,
            col: 0,
            row: 0,
        };

        worker.add_job(TileJob::new(tile, frame));
        assert_eq!(worker.pending_count(), 1);
    }
}
