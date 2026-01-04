# Video Compression Library

1. Frame Division (Superblocks)
AV1 divides each frame into superblocks of 128x128 pixels (larger than VP9's 64x64). These can be recursively partitioned into smaller blocks down to 4x4 pixels using more flexible partitioning patterns:

Square blocks: 128x128, 64x64, 32x32, 16x16, 8x8, 4x4
Rectangular blocks: 128x64, 64x128, 64x32, 32x64, etc.
Even 4x16 and 16x4 for fine details

This flexible partitioning adapts better to content boundaries.
2. Prediction (Intra and Inter)
Intra Prediction (within frame):
AV1 has 71 directional prediction modes (vs VP9's 10), allowing much more precise prediction of block content from neighboring pixels. Modes include:

DC (average) prediction
Smooth prediction (gradients)
Directional predictions at various angles
Paeth prediction (based on neighboring gradients)
Chroma from Luma (CfL) - predicts color from brightness

Inter Prediction (between frames):

Compound prediction: Can average predictions from two reference frames
Wedge prediction: Splits blocks diagonally with different predictions
OBMC (Overlapped Block Motion Compensation): Blends predictions at block boundaries for smoother motion
Warped motion: Can handle non-translational motion (zoom, rotation, perspective)
Supports up to 8 reference frames (vs 3 in VP9)

3. Motion Estimation
AV1's motion estimation is more sophisticated:

Sub-pixel accuracy: Up to 1/8 pixel precision (vs 1/4 in H.264)
Motion vectors: Can point to multiple reference frames
Global motion: Detects camera motion (pan, zoom, rotation) and applies to entire frame
Local motion: Individual block motion on top of global motion
Compound inter-intra: Combines inter-frame prediction with intra-frame prediction

4. Transform
AV1 uses multiple transform types instead of just DCT:
Transform sizes: From 4x4 up to 64x64
Transform types:

DCT (Discrete Cosine Transform) - for smooth content
ADST (Asymmetric Discrete Sine Transform) - for directional content
Identity transform - no transform for already sparse data
Hybrid transforms: Different horizontal and vertical transforms

AV1 intelligently selects the best transform for each block based on content characteristics.
5. Quantization
More advanced than VP9:

Adaptive quantization: Different quantization levels for different parts of the frame based on visual importance
Segmentation: Frame divided into up to 8 segments with different quantization parameters
Delta-Q: Per-superblock quantization adjustment
Perceptual optimization: Allocates more bits to visually important areas

The quantized coefficients store less information but at strategic quality loss points.
6. In-Loop Filtering
AV1 has three filtering stages to improve quality:
a) Deblocking Filter:

Removes blockiness artifacts at block boundaries
Adaptive strength based on content

b) CDEF (Constrained Directional Enhancement Filter):

Reduces ringing artifacts (halos around edges)
Directional filtering that follows edge contours
Removes mosquito noise

c) Loop Restoration Filter:

Wiener filter: Sharpens blurred details
Self-guided filter: Preserves edges while smoothing
Applied to entire frame for final quality enhancement

These filters run in the encoding loop so future frames can reference the improved version.
7. Entropy Coding
AV1 uses symbol-adaptive multi-symbol arithmetic coding:

More efficient than VP9's binary arithmetic coding
Adapts to video statistics in real-time
Context-dependent probability models
Can encode multiple symbols at once
Extremely efficient compression of quantized coefficients

8. Film Grain Synthesis
Unique to AV1:

Analyzes natural film grain in source video
Removes grain before encoding (saves bits)
Stores grain parameters in bitstream
Decoder re-synthesizes grain at playback
Results in authentic film look without encoding the noise

9. Frame Types
AV1 uses several frame types:

Key frames (I-frames): Fully independent, use only intra prediction
Inter frames (P-frames): Predict from previous frames
Bi-directional frames: Can reference both past and future frames
Switch frames: Allow random access without full keyframe overhead
Show-existing frames: Zero-bit frames that just display a previous frame again

10. Bitstream Assembly
All encoded data is packed into compressed bitstream:

Frame headers with metadata
Superblock coding information
Prediction modes
Motion vectors
Transform coefficients
Filter parameters
Tile organization (for parallel processing)

11. Tiles and Threading
For parallel processing:

Frame divided into tiles (rectangular regions)
Each tile can be encoded/decoded independently
Enables multi-threaded encoding and decoding
Critical for 4K/8K video performance


```
Input Video
    ↓
1. Split into 128x128 superblocks (recursive partitioning)
    ↓
2. Predict each block (71 intra modes or inter with motion)
    ↓
3. Calculate residual (actual - prediction)
    ↓
4. Choose best transform (DCT/ADST/Identity)
    ↓
5. Apply transform to residual
    ↓
6. Quantize coefficients (adaptive, perceptual)
    ↓
7. Apply in-loop filters (deblock, CDEF, restoration)
    ↓
8. Entropy encode (arithmetic coding)
    ↓
9. Add film grain parameters
    ↓
10. Pack into bitstream
    ↓
Compressed Video Output
```