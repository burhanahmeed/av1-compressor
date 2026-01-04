//! Tile-based parallel encoding.

mod worker;

pub use worker::{TileWorker, TileJob};

use crate::{EncoderConfig, EncoderError, Frame};
use rayon::prelude::*;

/// Tile-based parallel encoder.
///
/// Divides frames into tiles that can be encoded independently.
pub struct TileEncoder {
    /// Encoder configuration.
    config: EncoderConfig,

    /// Number of tile columns.
    tile_cols: u8,

    /// Number of tile rows.
    tile_rows: u8,

    /// Worker thread pool.
    workers: rayon::ThreadPool,
}

impl TileEncoder {
    /// Create a new tile encoder.
    pub fn new(config: EncoderConfig) -> Result<Self, EncoderError> {
        config.validate()?;

        let num_threads = std::thread::available_parallelism()
            .map(|p| p.get())
            .unwrap_or(4);

        let workers = rayon::ThreadPoolBuilder::new()
            .num_threads(num_threads)
            .build()
            .map_err(|e| EncoderError::Internal(format!("failed to create thread pool: {}", e)))?;

        Ok(Self {
            config: config.clone(),
            tile_cols: config.tile_cols,
            tile_rows: config.tile_rows,
            workers,
        })
    }

    /// Encode a frame using tile-based parallelism.
    pub fn encode_frame_parallel(
        &self,
        frame: &Frame,
    ) -> Result<Vec<EncodedTile>, EncoderError> {
        let tiles = self.create_tiles(frame)?;

        // Encode tiles in parallel
        let encoded_tiles: Result<Vec<_>, EncoderError> = self.workers.install(|| {
            tiles.into_par_iter().map(|tile| self.encode_tile(tile, frame)).collect()
        });

        encoded_tiles
    }

    /// Create tiles from a frame.
    fn create_tiles(&self, frame: &Frame) -> Result<Vec<Tile>, EncoderError> {
        let mut tiles = Vec::new();

        let tile_width = frame.width / self.tile_cols as u32;
        let tile_height = frame.height / self.tile_rows as u32;

        for ty in 0..self.tile_rows {
            for tx in 0..self.tile_cols {
                let x = tx as u32 * tile_width;
                let y = ty as u32 * tile_height;

                let tile = Tile {
                    x,
                    y,
                    width: tile_width,
                    height: tile_height,
                    col: tx,
                    row: ty,
                };

                tiles.push(tile);
            }
        }

        Ok(tiles)
    }

    /// Encode a single tile.
    fn encode_tile(&self, tile: Tile, _frame: &Frame) -> Result<EncodedTile, EncoderError> {
        // Placeholder: actual encoding would happen here
        Ok(EncodedTile {
            tile_col: tile.col,
            tile_row: tile.row,
            data: vec![],
        })
    }

    /// Get the number of tiles.
    pub fn tile_count(&self) -> usize {
        (self.tile_cols * self.tile_rows) as usize
    }
}

/// A tile (region of a frame).
#[derive(Clone, Debug)]
pub struct Tile {
    /// X offset in pixels.
    pub x: u32,

    /// Y offset in pixels.
    pub y: u32,

    /// Tile width in pixels.
    pub width: u32,

    /// Tile height in pixels.
    pub height: u32,

    /// Tile column index.
    pub col: u8,

    /// Tile row index.
    pub row: u8,
}

/// Encoded tile data.
#[derive(Clone, Debug)]
pub struct EncodedTile {
    /// Tile column index.
    pub tile_col: u8,

    /// Tile row index.
    pub tile_row: u8,

    /// Encoded data.
    pub data: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_encoder_new() {
        let config = EncoderConfig::default();
        let encoder = TileEncoder::new(config);
        assert!(encoder.is_ok());
    }

    #[test]
    fn test_tile_count() {
        let config = EncoderConfig {
            tile_cols: 2,
            tile_rows: 2,
            ..Default::default()
        };
        let encoder = TileEncoder::new(config).unwrap();
        assert_eq!(encoder.tile_count(), 4);
    }
}
