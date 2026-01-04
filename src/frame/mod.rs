//! Frame types and data structures.

mod types;
pub mod superblock;

pub use types::{Frame, FrameType, Plane, PlaneConfig};
pub use superblock::{Superblock, Block};

/// Pixel value type.
pub type Pixel = u8;

/// Difference/Residual type (larger range to avoid overflow).
pub type Diff = i16;

/// Coefficient type (after transform).
pub type Coef = i32;
