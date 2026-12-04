# DINOv2-Small ONNX — Run & Test Guide

## 1. Overview

Run the standalone `dinov2-engine` Rust project on Windows using Git Bash. The engine loads a local DINOv2-Small ONNX model, extracts a normalized 384-dimensional image embedding, and calculates cosine similarity between two images.

- Project: `C:/Projects/Personal/dinov2-engine`
- Model: `models/dinov2-small.onnx`
- Runtime: Rust + ONNX Runtime (CPU by default)
- Shell: Git Bash

## 2. Open the project

```bash
cd /c/Projects/Personal/dinov2-engine
pwd
```

Check the Rust environment and model file:

```bash
rustc --version
cargo --version
ls -lh models/dinov2-small.onnx
```

## 3. Check and build

Check source code for compilation errors:

```bash
cargo check
```

Build the optimized release executable:

```bash
cargo build --release
```

Check the executable:

```bash
ls -lh target/release/dinov2-engine.exe
```

## 4. Prepare test images

```bash
IMG1="/c/Users/trong/Pictures/Screenshots/images(1).jpg"
IMG2="/c/Users/trong/Pictures/Screenshots/images(2).jpg"

ls -lh "$IMG1" "$IMG2"
```

Keep the double quotes when passing filenames containing spaces or parentheses. These variables exist in the current Git Bash session only.

## 5. Run inference

### 5.1. Extract the embedding of one image

```bash
cargo run --release -- "$IMG1"
```

Expected output fields:

- `Model loaded`: Model initialization time.
- `Inference time`: Preprocessing and inference time for the first image, including embedding normalization.
- `Embedding size`: Expected value is `384`.
- `First 10 values`: First ten elements of the normalized embedding.

### 5.2. Compare two images

```bash
cargo run --release -- "$IMG1" "$IMG2"
```

The output includes `Cosine similarity`. Higher scores indicate more similar embedding directions; the theoretical range is -1 to 1. A score is not a probability or a percentage of matching content.

### 5.3. Run the executable directly

After building, Cargo is not needed to launch the executable:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Run from the project root because the current CLI loads the model using the relative path `models/dinov2-small.onnx`.

## 6. Test cases

### TC01 — Single-image inference

```bash
./target/release/dinov2-engine.exe "$IMG1"
```

Expected: execution succeeds and `Embedding size: 384` appears.

### TC02 — Identical image

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG1"
```

Expected: cosine similarity is approximately `1.0` (allow for floating-point error).

### TC03 — Compare two images

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Expected: a finite similarity score, approximately within `[-1, 1]`. No fixed score is required until the actual image content has been evaluated.

### TC04 — Reverse image order

```bash
./target/release/dinov2-engine.exe "$IMG2" "$IMG1"
```

Expected: approximately the same similarity as TC03.

### TC05 — Missing image

```bash
./target/release/dinov2-engine.exe "./nonexistent-image.jpg"
echo $?
```

Expected: a file-loading error and a non-zero exit status, assuming the model loads successfully and the test file does not exist.

### TC06 — Measure total execution time

```bash
time ./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

`real` is total elapsed wall-clock time, including process startup, model loading and both images. The current CLI's `Inference time` field measures only the first image. Repeat the command to observe variation; each invocation loads a new model session.

## 7. Rust automated tests and formatting

```bash
cargo fmt --check
cargo test
cargo test --release
```

`cargo test` only executes tests already defined in the source. The initial sample implementation has no dedicated automated tests; a successful run showing `0 tests` does not verify inference or similarity quality. Use the manual test cases above for now.

## 8. Quick run

```bash
cd /c/Projects/Personal/dinov2-engine
cargo run --release -- "/c/Users/trong/Pictures/Screenshots/a1.png" "/c/Users/trong/Pictures/Screenshots/t2.png"
```

## 9. Notes

- No Python, PyTorch or Transformers runtime is required.
- Build-time dependency downloads may require internet access. Inference uses the local model and installed runtime.
- The CLI currently supports one image or a pair of images; folder scanning, batching and clustering are not implemented in the sample.
- DINOv2 embeddings measure visual similarity, not guaranteed identity matching. Calibrate thresholds using representative image pairs.
- Commands and expected results are based on the sample project design; they have not been executed on the target Windows machine.
