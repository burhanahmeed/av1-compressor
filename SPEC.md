# AV1 Video Compression Library - Rust Implementation Spec

## Project Overview

**Name**: `av1-compressor` (working title)
**Language**: Rust
**Goal**: A performant, safe, and ergonomic Rust library for compressing video using the AV1 codec.

### Design Principles

1. **Safety First**: Leverage Rust's type system for memory safety without sacrificing performance
2. **Performance**: Zero-cost abstractions, SIMD where possible, parallel processing via Rayon
3. **Ergonomics**: Clean API following Rust conventions
4. **Modularity**: Clear separation of concerns for testing and maintainability

---

## Architecture Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                         Public API Layer                         │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐              │
│  │  Builder    │  │  Encoder    │  │   Config    │              │
│  │   API       │  │   API       │  │    Types    │              │
│  └─────────────┘  └─────────────┘  └─────────────┘              │
└─────────────────────────────────────────────────────────────────┘
                                ↓
┌─────────────────────────────────────────────────────────────────┐
│                      Core Encoder Engine                         │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐              │
│  │    Frame    │  │  Partition  │  │  Prediction │              │
│  │  Manager    │  │   Module    │  │   Module    │              │
│  └─────────────┘  └─────────────┘  └─────────────┘              │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐              │
│  │  Transform  │  │Quantization │  │   Filters   │              │
│  │   Module    │  │   Module    │  │   Module    │              │
│  └─────────────┘  └─────────────┘  └─────────────┘              │
│  ┌─────────────┐  ┌─────────────┐                               │
│  │ Entropy     │  │  Bitstream  │                               │
│  │   Encoder   │  │  Packer     │                               │
│  └─────────────┘  └─────────────┘                               │
└─────────────────────────────────────────────────────────────────┘
                                ↓
┌─────────────────────────────────────────────────────────────────┐
│                    Infrastructure Layer                          │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐              │
│  │   Memory    │  │  Threading  │  │   I/O       │              │
│  │  Pool       │  │  (Rayon)    │  │  Handler    │              │
│  └─────────────┘  └─────────────┘  └─────────────┘              │
└─────────────────────────────────────────────────────────────────┘
```

---

## Module Structure

```
av1-compressor/
├── Cargo.toml
├── src/
│   ├── lib.rs                    # Public API exports
│   ├── encoder/
│   │   ├── mod.rs                # Encoder orchestration
│   │   ├── builder.rs            # EncoderBuilder for config
│   │   └── state.rs              # EncoderState management
│   ├── frame/
│   │   ├── mod.rs                # Frame types and management
│   │   ├── types.rs              # FrameType, YUV buffers
│   │   └── superblock.rs         # Superblock structures
│   ├── partition/
│   │   ├── mod.rs                # Partitioning logic
│   │   ├── patterns.rs           # Partition patterns
│   │   └── decision.rs           # Partition decision heuristics
│   ├── prediction/
│   │   ├── mod.rs
│   │   ├── intra.rs              # 71 intra prediction modes
│   │   ├── inter.rs              # Inter-frame prediction
│   │   ├── motion.rs             # Motion estimation
│   │   └── compound.rs           # Compound prediction
│   ├── transform/
│   │   ├── mod.rs
│   │   ├── dct.rs                # DCT transforms
│   │   ├── adst.rs               # ADST transforms
│   │   ├── identity.rs           # Identity transform
│   │   └── selector.rs           # Transform type selection
│   ├── quantization/
│   │   ├── mod.rs
│   │   ├── adaptive.rs           # Adaptive quantization
│   │   ├── delta_q.rs            # Per-superblock delta-Q
│   │   └── segmentation.rs       # Frame segmentation
│   ├── filter/
│   │   ├── mod.rs
│   │   ├── deblock.rs            # Deblocking filter
│   │   ├── cdef.rs               # CDEF filter
│   │   └── restoration.rs        # Loop restoration filter
│   ├── entropy/
│   │   ├── mod.rs
│   │   ├── arithmetic.rs         # Arithmetic coding
│   │   ├── context.rs            # Context models
│   │   └── symbol.rs             # Symbol encoding
│   ├── bitstream/
│   │   ├── mod.rs
│   │   ├── writer.rs             # Bitstream writer
│   │   ├── header.rs             # Frame/header writing
│   │   └── obu.rs                # Open Bitstream Units
│   ├── tile/
│   │   ├── mod.rs                # Tile-based parallelism
│   │   └── worker.rs             # Tile worker threads
│   └── filmgrain/
│       ├── mod.rs
│       ├── analysis.rs           # Grain analysis
│       └── synthesis.rs          # Grain parameters
├── benches/                       # Benchmarks
├── tests/                         # Integration tests
└── examples/                      # Usage examples
```

---

## Core Data Types

### Public API Types

```rust
// src/lib.rs - Public API

/// Main encoder configuration
#[derive(Clone, Debug)]
pub struct EncoderConfig {
    /// Target bitrate in bits per second
    pub bitrate: u32,

    /// Frame rate (numerator, denominator)
    pub fps: (u32, u32),

    /// Video dimensions
    pub dimensions: (u32, u32),

    /// Quality/Speed preset (0-10, higher = faster)
    pub speed_preset: u8,

    /// Number of tiles for parallel processing
    pub tile_cols: u8,
    pub tile_rows: u8,

    /// Enable film grain synthesis
    pub film_grain_enabled: bool,

    /// Keyframe interval (frames)
    pub keyframe_interval: u32,
}

/// Encoder state - main API entry point
pub struct Encoder {
    config: EncoderConfig,
    state: encoder::EncoderState,
    frame_count: u64,
}

/// Result of encoding a frame
pub struct EncodedFrame {
    /// Compressed data
    pub data: Vec<u8>,

    /// Frame type
    pub frame_type: FrameType,

    /// Presentation timestamp
    pub pts: u64,

    /// Whether this is a keyframe
    pub is_keyframe: bool,
}

/// Frame types in AV1
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameType {
    Key,        // I-frame - fully independent
    Inter,      // P-frame - predicts from past
    BiDir,      // B-frame - bidirectional prediction
    Switch,     // Switch frame for random access
    ShowExisting, // Zero-bit reference frame
}

/// Input frame - YUV 4:2:0 format
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub y_plane: Vec<u8>,
    pub u_plane: Vec<u8>,
    pub v_plane: Vec<u8>,
    pub stride_y: usize,
    pub stride_uv: usize,
}
```

### Internal Core Types

```rust
// src/frame/superblock.rs

/// AV1 superblock - always 128x128 at SB-128 mode
#[derive(Debug)]
pub struct Superblock {
    /// Superblock coordinates (in superblocks)
    pub x: u32,
    pub y: u32,

    /// Partition tree for this superblock
    pub partitions: PartitionTree,

    /// Per-block data
    pub blocks: Vec<Block>,

    /// Quantization delta for this superblock
    pub delta_q: i8,
}

/// Block within a partition
#[derive(Debug)]
pub struct Block {
    /// Block position relative to superblock
    pub x: u8,
    pub y: u8,

    /// Block size (log2: 4=16x16, 3=8x8, etc.)
    pub size_log2: u8,

    /// Prediction mode
    pub prediction: PredictionMode,

    /// Motion vector (for inter frames)
    pub motion_vector: Option<MotionVector>,

    /// Transform type
    pub transform: TransformType,

    /// Quantized coefficients
    pub coefficients: Coefficients,
}

/// Partition patterns for recursive splitting
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Partition {
    None(BlockSize),           // No split
    Horizontal,                // Split horizontally
    Vertical,                  // Split vertically
    Quad,                      // 4-way split
}

// src/prediction/mod.rs

/// All 71 intra prediction modes + inter modes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictionMode {
    // Intra modes
    DC,
    V,
    H,
    Smooth,
    SmoothV,
    SmoothH,
    Paeth,
    Directional(u8),  // 0-63 directional angles
    ChromaFromLuma,

    // Inter modes
    NEARESTMV,
    NEARMV,
    ZEROMV,
    NEWMV,
    Compound,
    CompoundWarped,
}

/// Motion vector with sub-pixel precision
#[derive(Clone, Copy, Debug)]
pub struct MotionVector {
    pub x: i16,  // 1/8 pixel units
    pub y: i16,  // 1/8 pixel units
    pub ref_frame: ReferenceFrame,
}

/// Reference frame selection
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceFrame {
    Intra,
    Last(u8),      // Last frame (1-3 for multiple references)
    Next(u8),      // Future frame
    Golden,
    AltRef,
}

// src/transform/mod.rs

/// Transform types used in AV1
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransformType {
    DCT,
    ADST,
    FlipADST,
    Identity,
    // Hybrid combinations
    DCT_DCT,
    DCT_ADST,
    ADST_DCT,
    ADST_ADST,
}
```

---

## Encoder Pipeline

The encoder follows this flow for each frame:

```rust
// src/encoder/mod.rs

impl Encoder {
    pub fn encode_frame(&mut self, frame: Frame) -> Result<EncodedFrame, Error> {
        // 1. Determine frame type
        let frame_type = self.determine_frame_type();

        // 2. Divide frame into superblocks (128x128)
        let mut superblocks = self.create_superblocks(&frame);

        // 3. For each superblock:
        for sb in &mut superblocks {
            // 3a. Partition decision (recursive)
            self.partition_superblock(sb, &frame);

            // 3b. For each block in partition:
            for block in &mut sb.blocks {
                // 3b-i. Prediction
                self.predict_block(block, &frame);

                // 3b-ii. Calculate residual
                let residual = self.calculate_residual(block, &frame);

                // 3b-iii. Transform selection and application
                let transform = self.select_transform(block);
                let coeffs = self.apply_transform(&residual, transform);

                // 3b-iv. Quantization
                let quantized = self.quantize(&coeffs, sb.delta_q);

                block.coefficients = quantized;
                block.transform = transform;
            }

            // 3c. Calculate delta-Q for next superblock
            sb.delta_q = self.calculate_delta_q(sb);
        }

        // 4. Apply in-loop filters (reconstruct for reference)
        let reconstructed = self.reconstruct_frame(&superblocks, &frame);

        // 4a. Deblocking filter
        let deblocked = filter::deblock(&reconstructed);

        // 4b. CDEF
        let cdefed = filter::cdef(&deblocked);

        // 4c. Loop restoration
        let restored = filter::restore(&cdefed);

        // 5. Store reference frame
        self.store_reference(&restored, frame_type);

        // 6. Entropy encode all blocks
        let encoded_data = self entropy_encode(&superblocks, frame_type);

        // 7. Pack into bitstream
        let bitstream = self.pack_bitstream(encoded_data, frame_type);

        Ok(EncodedFrame {
            data: bitstream,
            frame_type,
            pts: self.frame_count,
            is_keyframe: frame_type == FrameType::Key,
        })
    }
}
```

---

## Key Module Specifications

### 1. Partition Module (`src/partition/`)

**Responsibility**: Recursively partition superblocks into optimal block sizes.

**Key Functions**:
```rust
/// Decide how to partition a block based on content complexity
pub fn decide_partition(
    block: &Region,
    frame: &Frame,
    mode: PredictionMode,
    depth: u8,
) -> Partition;

/// Calculate content complexity (variance, edge density)
pub fn calculate_complexity(region: &Region) -> f64;

/// Rate-distortion optimization for partition decision
pub fn rdo_partition(
    partition: Partition,
    region: &Region,
    frame: &Frame,
) -> f64;  // Returns RD cost
```

**Partition Sizes Supported**:
- Square: 128x128, 64x64, 32x32, 16x16, 8x8, 4x4
- Rectangular: 128x64, 64x128, 64x32, 32x64, 32x16, 16x32
- Extended: 16x4, 4x16

### 2. Prediction Module (`src/prediction/`)

**Intra Prediction** (`intra.rs`):
```rust
/// Apply one of 71 intra prediction modes
pub fn predict_intra(
    mode: IntraMode,
    block: &Region,
    frame: &Frame,
) -> Vec<i16>;

/// Generate boundary pixels for prediction
pub fn get_boundary_pixels(
    block: &Region,
    frame: &Frame,
) -> BoundaryPixels;
```

**Inter Prediction** (`inter.rs`):
```rust
/// Motion estimation - find best matching block
pub fn estimate_motion(
    block: &Region,
    frame: &Frame,
    reference: &Frame,
    precision: SubpixelPrecision,
) -> MotionVector;

/// Full-pixel motion search
pub fn search_fullpixel(
    block: &Region,
    reference: &Frame,
    range: u8,
) -> MotionVector;

/// Sub-pixel refinement (1/8 pixel precision)
pub fn refine_subpixel(
    mv: MotionVector,
    block: &Region,
    reference: &Frame,
) -> MotionVector;

/// Warp motion for global motion compensation
pub fn warp_motion(
    block: &Region,
    params: &GlobalMotionParams,
) -> Vec<i16>;
```

### 3. Transform Module (`src/transform/`)

```rust
/// Apply 2D transform to residual block
pub fn forward_transform(
    residual: &[i16],
    size: BlockSize,
    tx_type: TransformType,
) -> Vec<i32>;

/// Transform size selection based on content
pub fn select_transform_size(
    block: &Block,
    residual: &[i16],
) -> TransformSize;

/// Transform type selection (DCT vs ADST)
pub fn select_transform_type(
    block: &Block,
    residual: &[i16],
) -> TransformType;
```

**Transform Sizes**: 4x4, 8x8, 16x16, 32x32, 64x64

### 4. Quantization Module (`src/quantization/`)

```rust
/// Quantize transform coefficients
pub fn quantize(
    coeffs: &[i32],
    q_index: u8,
    tx_size: TransformSize,
) -> Vec<i32>;

/// Dequantize for reconstruction
pub fn dequantize(
    quantized: &[i32],
    q_index: u8,
    tx_size: TransformSize,
) -> Vec<i32>;

/// Calculate adaptive QP based on frame content
pub fn calculate_adaptive_qp(
    frame: &Frame,
    base_qp: u8,
) -> Vec<u8>;

/// Per-superblock delta-Q calculation
pub fn calculate_delta_q(
    superblock: &Superblock,
    base_qp: u8,
) -> i8;
```

### 5. Filter Module (`src/filter/`)

**Deblocking** (`deblock.rs`):
```rust
/// Apply deblocking filter to frame
pub fn deblock_frame(
    frame: &mut Frame,
    params: &DeblockParams,
);

/// Filter a single block boundary
pub fn filter_boundary(
    boundary: &Boundary,
    strength: u8,
);
```

**CDEF** (`cdef.rs`):
```rust
/// Constrained Directional Enhancement Filter
pub fn apply_cdef(
    frame: &mut Frame,
    params: &CdefParams,
);

/// Find edge direction for a block
pub fn find_direction(
    block: &Block,
) -> Direction;
```

**Loop Restoration** (`restoration.rs`):
```rust
/// Wiener filter for sharpening
pub fn wiener_filter(
    frame: &mut Frame,
    params: &WienerParams,
);

/// Self-guided filter
pub fn self_guided_filter(
    block: &Block,
    sigma: f32,
) -> Vec<u8>;
```

### 6. Entropy Module (`src/entropy/`)

```rust
/// Arithmetic encoder with multi-symbol support
pub struct ArithmeticEncoder {
    low: u32,
    high: u32,
    buffer: Vec<u8>,
}

impl ArithmeticEncoder {
    pub fn encode_symbol(
        &mut self,
        symbol: u32,
        cdf: &CDF,
    );

    pub fn finalize(self) -> Vec<u8>;
}

/// Context-adaptive CDF tables
pub struct CDF {
    pub values: Vec<u16>,
}

/// Update CDF based on encoded symbols
pub fn update_cdf(cdf: &mut CDF, symbol: u32);
```

### 7. Bitstream Module (`src/bitstream/`)

```rust
/// Bitstream writer with efficient bit packing
pub struct BitWriter {
    buffer: Vec<u8>,
    bit_offset: u8,
    accumulator: u64,
}

impl BitWriter {
    pub fn write_bits(&mut self, value: u64, bits: u8);
    pub fn write_ue(&mut self, value: u32);  // Unsigned exp-golomb
    pub fn write_se(&mut self, value: i32);  // Signed exp-golomb
    pub fn finalize(mut self) -> Vec<u8>;
}

/// Write OBU (Open Bitstream Unit)
pub fn write_obu(
    writer: &mut BitWriter,
    header: &OBUHeader,
    payload: &[u8],
);
```

### 8. Tile/Threading Module (`src/tile/`)

```rust
/// Tile-based parallel encoding
pub struct TileEncoder {
    tiles: Vec<Tile>,
    workers: ThreadPool,
}

impl TileEncoder {
    /// Encode frame using multiple tiles in parallel
    pub fn encode_frame_parallel(
        &mut self,
        frame: &Frame,
    ) -> Vec<EncodedTile> {
        self.tiles.par_iter()
            .map(|tile| self.encode_tile(tile, frame))
            .collect()
    }
}
```

---

## Dependencies (Cargo.toml)

```toml
[package]
name = "av1-compressor"
version = "0.1.0"
edition = "2021"

[dependencies]
# Parallel processing
rayon = "1.10"

# SIMD for transforms/quantization
wide = "0.7"

# Efficient containers
ahash = "0.8"

# Error handling
thiserror = "1.0"
anyhow = "1.0"

# Logging
log = "0.4"
tracing = "0.1"

# Optional: Rav1e integration for reference
rav1e = { version = "0.7", optional = true }

# Video I/O
y4m = { version = "0.8", optional = true }

[dev-dependencies]
criterion = "0.5"
proptest = "1.4"

[features]
default = []
benchmark = []
reference-compare = ["rav1e"]
```

---

## Implementation Phases

### Phase 1: Foundation (MVP)
- [x] Project structure and basic types
- [x] Frame/superblock data structures
- [x] Simple partitioning (uniform 64x64 blocks)
- [x] Basic intra prediction (DC, V, H, Smooth modes)
- [x] DCT transform (4x4, 8x8 implementations)
- [x] Simple uniform quantization
- [x] Basic bitstream output
- [x] Mode decision with SSE
- [x] Residual calculation
- [x] Main encoding pipeline integration
- [x] YUV input helper
- [ ] Optimize entropy encoding for large coefficient arrays
- [ ] Ensure entropy coding produces valid bitstream
- [ ] Fix OBU bitstream output for AV1 compliance
- [ ] Verify output with reference decoder

**Deliverable**: Can encode frames at very low quality, produces valid-ish bitstream

### Phase 2: Core Features
- [ ] All 71 intra prediction modes
- [ ] Recursive partitioning with RD optimization
- [ ] ADST transforms
- [ ] Adaptive quantization
- [ ] Deblocking filter
- [ ] Inter-frame prediction (motion estimation)
- [ ] Reference frame management

**Deliverable**: Usable quality, supports P-frames

### Phase 3: Advanced Features
- [ ] Sub-pixel motion estimation
- [ ] Compound prediction
- [ ] CDEF filter
- [ ] Loop restoration filter
- [ ] Entropy coding with CDF adaptation
- [ ] B-frame support
- [ ] Film grain synthesis

**Deliverable**: Good quality, competitive with x265

### Phase 4: Performance & Polish
- [ ] Tile-based parallel encoding
- [ ] SIMD optimization for critical paths
- [ ] Rate control
- [ ] 2-pass encoding
- [ ] Comprehensive testing
- [ ] API documentation

**Deliverable**: Production-ready, competitive performance

---

## Public API Usage Example

```rust
use av1_compressor::{Encoder, EncoderConfig, Frame};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Configure encoder
    let config = EncoderConfig::builder()
        .dimensions(1920, 1080)
        .bitrate(5_000_000)  // 5 Mbps
        .fps(60, 1)
        .speed_preset(6)     // Balanced speed/quality
        .build()?;

    // Create encoder
    let mut encoder = Encoder::new(config)?;

    // Read input frame (YUV format)
    let frame = read_yuv_frame("input.yuv", 1920, 1080)?;

    // Encode frame
    let encoded = encoder.encode_frame(frame)?;

    // Write output
    std::fs::write("output.obu", &encoded.data)?;

    Ok(())
}
```

---

## Testing Strategy

### Unit Tests
- Each module has comprehensive unit tests
- Property-based testing for transforms/quantization
- Test vectors from AV1 spec conformance

### Integration Tests
- Full encode/decode roundtrip
- Bitstream validation against reference decoder
- PSNR/SSIM quality metrics

### Benchmarks
- Encoding speed vs quality presets
- Memory usage profiling
- Comparison with rav1e/libaom

---

## Open Questions / Trade-offs

1. **Reference Implementation**: Use rav1e components or implement from scratch?
   - Recommendation: Start from scratch for learning, use rav1e for bitstream validation

2. **SIMD Strategy**: Use `wide` crate or custom intrinsics?
   - Recommendation: `wide` for portability, intrinsics for hot paths

3. **Memory Management**: Custom pool or standard allocator?
   - Recommendation: Standard allocator initially, custom pool if profiling shows benefit

4. **Motion Estimation**: Full search vs diamond search?
   - Recommendation: Start with diamond search, offer full search as quality option

5. **Rate Control**: CBR vs VBR vs CRF?
   - Recommendation: CRF initially, add CBR/VBR later
