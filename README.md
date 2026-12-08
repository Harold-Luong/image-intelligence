# Image Intelligence

A local AI-powered image intelligence platform for visual similarity search, duplicate candidate discovery, image clustering, and image organization, built with Rust, ONNX Runtime, Tauri, and Vue.

The current implementation uses DINOv2-Small to extract image embeddings and group visually similar images locally. Image analysis does not require a cloud AI service.

YuNet + SFace are integrated into the CLI and desktop for face detection, alignment, comparison and folder-wide face similarity grouping. Person naming and verified identity assignment are not implemented.

The shared library now persists membership and indexing history in SQLite, with incremental DINOv2/YuNet/SFace processing, pause/resume/retry, paginated files and selective cache management. See the [library guide](docs/UNIFIED_LIBRARY.vi.md), [face cache guide](docs/FACE_CACHE.vi.md), and [verification and remaining work](docs/CACHE_HANDOFF.vi.md). Existing search/grouping limits remain 500 images / 2,000 faces; indexing a larger library does not remove those limits.

## Features

- DINOv2-Small ONNX inference with normalized 384-dimensional embeddings.
- Single-image embedding extraction and pairwise cosine similarity.
- Recursive folder scanning and automatic visual similarity clustering.
- Desktop UI with image previews, group galleries, and scan progress.
- Reference image similarity, group average/minimum similarity, and pairwise similarity matrices.
- Persistent SQLite embedding cache keyed by image content, model checksum, and feature version.
- SHA-256 content hashing and lazy model initialization.
- Re-clustering from in-memory embeddings without repeating neural network inference.
- Query-to-collection image retrieval with exact cosine ranking, threshold/Top-K modes, and SHA-256 duplicate indicators.
- Optional multi-scale retrieval with Global/Full/Upper/Lower views, independent view caches, cross-view diagnostics, and configurable scoring.
- Tìm kiếm bằng 1–20 ảnh tham chiếu, fusion MAX/AVERAGE/CENTROID/HYBRID, trọng số tùy chỉnh và hủy tìm kiếm; giữ nguyên kết quả single-reference khi chỉ còn một mẫu hợp lệ.
- Duplicate detection using SHA-256 plus whole-image matching across resize, format and compression variants, with a quality-based keeper recommendation and confirmed Windows Recycle Bin cleanup.
- Standalone CLI and CSV export for folder scan results.
- YuNet face detection CLI with model inspection, single-scale/multi-scale detection, and annotated image output.
- Desktop **Khuôn mặt → Nhóm theo thư mục**: recursive folder scanning, SFace grouping, source previews, exclusion/restoration and threshold changes without repeated inference. See the [Vietnamese usage guide and limits](docs/FACE_FOLDER_GROUPING.vi.md).
- Desktop **Khuôn mặt → Tìm nhân vật**: search a library using faces in a reference image. Select specific faces or leave selection empty to use all valid faces; images matching any reference face are ranked by their best face score. Reuse the scanned library when changing the threshold or selection. See the [Vietnamese guide](docs/FACE_SEARCH.vi.md).

HNSW vector search and a labeled identity gallery are not implemented. DINOv2 similarity alone does not establish file equality or character identity; use the separate exact-duplicate screen for cleanup.

## 1. Technology Stack

| Component           | Technology                         |
| ------------------- | ---------------------------------- |
| Core engine         | Rust (edition 2024)                |
| Inference           | ONNX Runtime via `ort` 2.0.0-rc.10 |
| AI models           | DINOv2-Small (retrieval), YuNet (detection), SFace (face embeddings) |
| Image preprocessing | Rust `image` crate                 |
| Persistent cache    | SQLite via `rusqlite`              |
| Content hashing     | SHA-256                            |
| Desktop framework   | Tauri 2                            |
| Frontend            | Vue 3, TypeScript, Vite            |
| Package managers    | Cargo, npm                         |

## 2. Prerequisites (Windows)

The current development workflow targets Windows 11 x64 using Git Bash and the Rust MSVC toolchain. Other platforms have not been verified.

Install the following before cloning:

| Requirement                                        | Installation                                               |
| -------------------------------------------------- | ---------------------------------------------------------- |
| Git for Windows (includes Git Bash)                | https://git-scm.com/download/win                           |
| Visual Studio C++ Build Tools                      | https://visualstudio.microsoft.com/visual-cpp-build-tools/ |
| Microsoft Edge WebView2 Runtime                    | https://developer.microsoft.com/microsoft-edge/webview2/   |
| Rust stable (MSVC toolchain, edition 2024 support) | https://rustup.rs/                                         |
| Node.js LTS and npm                                | https://nodejs.org/en/download                             |

When installing Visual Studio Build Tools, select **Desktop development with C++**, including MSVC x64/x86 build tools and a Windows SDK. WebView2 is usually already available on Windows 11; install it if missing. See the [official Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

Node.js 24 LTS is a suggested development baseline, subject to the project's `package.json` requirements. No global Tauri CLI, Python, PyTorch, Transformers, or separate SQLite installation is required for the current setup. Cargo may download native ONNX Runtime binaries during the first build when the default download features are enabled.

Open a new Git Bash window after installation and verify:

```bash
git --version
rustc --version
cargo --version
rustup show active-toolchain
node --version
npm --version
```

For Windows x64, the Rust toolchain should target `x86_64-pc-windows-msvc`. If necessary:

```bash
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup default stable-x86_64-pc-windows-msvc
```

## 3. Clone the Repository

Choose any directory for your local checkout:

```bash
git clone https://github.com/Harold-Luong/image-intelligence.git
cd image-intelligence
```

If the repository is private, authenticate using a GitHub account with access. The local directory does not have to be named `dinov2-engine`; the Rust crate keeps that name for now.

All commands below use Git Bash. Unless specified otherwise, run them from the repository root.

## 4. Download the DINOv2 ONNX Model

The model is not intended to be committed to Git. Download it separately after cloning.

- Original model: [facebook/dinov2-small](https://huggingface.co/facebook/dinov2-small)
- ONNX conversion: [onnx-community/dinov2-small-ONNX](https://huggingface.co/onnx-community/dinov2-small-ONNX)
- Model variant: full-size `onnx/model.onnx` (approximately 88.5 MB)
- Expected local path: `models/dinov2-small.onnx`

The following URL pins the model to a specific Hugging Face revision for reproducibility:

```bash
mkdir -p models
curl -fL --retry 3 -o models/dinov2-small.onnx \
  https://huggingface.co/onnx-community/dinov2-small-ONNX/resolve/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx
```

Verify the downloaded file:

```bash
ls -lh models/dinov2-small.onnx
printf '%s\n' '6266c3cd72db6953cecdcbfeab9422a9f783d96f1a4e296ba70ffbac43b54a18  models/dinov2-small.onnx' | sha256sum -c -
```

Expected checksum result:

```text
models/dinov2-small.onnx: OK
```

If the checksum fails, download the model again. Do not substitute a quantized or differently exported model without checking compatibility with the Rust engine. See the [model file and published checksum](https://huggingface.co/onnx-community/dinov2-small-ONNX/blob/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx).

## 5. Build and Test the Rust Engine

From the repository root:

```bash
cargo check --lib
cargo build --release --bin dinov2-engine
```

Cargo downloads and builds dependencies automatically. The first build requires internet access unless all dependencies and native runtime binaries are already cached.

Verify the executable:

```bash
ls -lh target/release/dinov2-engine.exe
```

### 5.1. Prepare test images

Use any two local images. Replace the example paths with actual files on your machine:

```bash
IMG1="/c/path/to/image1.jpg"
IMG2="/c/path/to/image2.jpg"
ls -lh "$IMG1" "$IMG2"
```

Keep paths quoted, especially when filenames contain spaces or parentheses.

### 5.2. Extract an embedding

```bash
cargo run --release --bin dinov2-engine -- "$IMG1"
```

Expected fields include model loading time, inference time, embedding size (`384`), and the first ten embedding values.

### 5.3. Compare two images

```bash
cargo run --release --bin dinov2-engine -- "$IMG1" "$IMG2"
```

After building, the executable can also be launched directly:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Run the CLI from the repository root because the current implementation uses a relative model path. Cosine similarity theoretically ranges from -1 to 1; higher values mean more aligned embeddings, not a probability or percentage of matching content.

### 5.4. Scan a folder via CLI

```bash
IMG_DIR="/c/path/to/images"
cargo run --release --bin scan -- "$IMG_DIR" 0.80
```

The existing folder scan CLI recursively discovers supported image files, extracts features, compares embeddings, and groups similar images. Generated reports include:


```text
output/groups.csv
output/similarity.csv
```

The CLI scanner is a separate entry point; do not assume it uses the Desktop UI's SQLite cache or in-memory snapshot unless the implementation has been refactored to share them.

### 5.5. Detect faces with YuNet (development CLI)

Run from the repository root with the model at `models/face_detection_yunet_2026may.onnx`. This is the path currently fixed in `src/face_engine/yunet.rs`; the CLI has no model-path argument. These commands use YuNet independently of DINOv2.

```bash
cargo run --release --bin face_cli -- inspect
cargo run --release --bin face_cli -- detect "path/to/image.jpg" 0.7 640 "faces-single.png"
cargo run --release --bin face_cli -- detect-multiscale "path/to/image.jpg" 0.5 1280 "faces-multiscale.png"
```

Syntax: `face_cli detect|detect-multiscale <image> [threshold] [max_side] [output]`. Arguments are positional; supply earlier optional arguments to set a later one.

| Command | Default threshold | Default max side | Behavior |
| --- | ---: | ---: | --- |
| `inspect` | — | — | Run a zero-filled `[1, 3, 320, 320]` tensor and print output shapes/counts; no image detection |
| `detect` | 0.7 | 640 | Detect at one resized resolution |
| `detect-multiscale` | 0.5 | 1280 | Combine resolutions from 320/640/1280 up to `max_side`, plus `max_side`, then remove overlapping detections |

`threshold` must be finite and in `[0, 1]`; `max_side` must be in `[32, 4096]`. Images are not upscaled, and duplicate effective resolutions are skipped in multi-scale mode. Both detection commands default to `face-detected.png` and reject an output path that already exists. The output's parent directory must exist.

The CLI prints timing, face count, confidence, bounding boxes `[x, y, width, height]`, and five landmark coordinates in original-image pixels. It saves a copy with green boxes and red landmarks, including when no faces are found. Confidence is a detection score, not identity similarity; `Face #1` is an index within that run, not a person ID.

The CLI also provides `align <image> [output_directory]`, `embed <image>` and `compare <image1> <image2> [threshold]`; the latter two require exactly one face per image and `models/face_recognition_sface_2021dec.onnx`. Desktop supports multiple faces, comparison and [folder grouping](docs/FACE_FOLDER_GROUPING.vi.md). Persistent face caching is used by desktop and the new `scan-faces <folder> [cache_directory] [--strict]` command; `cache-status [cache_directory]` reports stored data. A labeled identity gallery is not implemented. YuNet multi-scale varies input resolution; DINOv2 multi-scale retrieval compares spatial views.

See the [Vietnamese project flow](docs/PROJECT_FLOW.vi.md#81-phát-hiện-khuôn-mặt-bằng-yunet--cli) for preprocessing and SFace integration.

## 6. Run the Desktop Application

From the repository root:

```bash
cd desktop
npm ci
```

`npm ci` installs the versions recorded in `package-lock.json`. If the lockfile is missing, use `npm install` instead.

Verify the frontend and local Tauri CLI:

```bash
npm run tauri -- --version
npm run build
```

Check the Rust backend:

```bash
cd src-tauri
cargo check
cd ..
```

Launch the desktop app in development mode:

```bash
npm run tauri dev
```

For optimized inference and clustering in development:

```bash
npm run tauri dev -- --release
```

The existing Tauri Dialog plugin and asset protocol configuration should already be included in the source. Do not re-add the plugin or change its permissions on a fresh checkout unless required by an actual configuration issue.

### 6.1. Compare Images

1. Open the desktop application.
2. Select Image A and Image B.
3. Click **Compare Images**.
4. Review both images, the cosine similarity score, and execution time.

### 6.2. Folder Scanner

1. In **Thư mục ảnh dùng chung**, click **Chọn và quét thư mục**. This discovers the image files and prepares their AI features once for the current session.
2. Use **Tìm ảnh giống mẫu**, **Nhóm ảnh giống nhau**, or **Ảnh trùng lặp** with that same source. Switching tabs preserves results and does not rescan the directory.
3. In **Nhóm ảnh giống nhau**, select the grouping threshold (initially `0.80`) and click **Nhóm ảnh**. Grouping reuses the prepared vectors without rediscovery or new inference.
4. Use **Đổi thư mục** to replace the shared source. This clears all previous results, including duplicate cleanup candidates. Canceling the folder dialog keeps the current source.
5. Use **Cập nhật thư viện** after adding, removing, renaming or editing files outside the app. Unchanged image content reuses the persistent cache. The shared library membership and compatible cached results are restored after restarting.

Duplicate detection uses the discovered file list, including files whose AI extraction failed, and performs its own content/quality checks when requested. It does not walk the directory again or use AI similarity to decide which files to remove. **So sánh ảnh** remains an independent comparison of two manually selected images.

For initial testing, use a directory containing around 20–100 images. The current Desktop scanner is limited to 500 discovered images.

The shared-library browser regression test is `desktop/scripts/smoke-shared-library.mjs`. With Vite running, run `node scripts/smoke-shared-library.mjs` from `desktop`; it uses an external Playwright installation (`PLAYWRIGHT_MODULE`) and Edge by default. It checks one-scan reuse across all three tools, folder cancellation/replacement, failed scans, automatic refresh after cleanup, and narrow layouts with a mocked Tauri bridge.

### 6.3. Embedding Cache and Re-clustering

The first scan stores successfully extracted embeddings in a local SQLite database. Subsequent scans can reuse these embeddings when the image content and model/feature version match.

| UI field or action | Meaning                                                                       |
| ------------------ | ----------------------------------------------------------------------------- |
| Cache Hits         | Images whose embeddings were reused during the last scan                      |
| New Embeddings     | Images whose embeddings were newly extracted and saved during the last scan   |
| Chọn và quét thư mục | Discover files and prepare shared image features once; grouping runs on request |
| Nhóm ảnh / Áp dụng cách nhóm mới | Group the shared vectors in RAM without new inference |

To test:

1. Scan a folder for the first time.
2. Scan it again without changing the files. Expect zero new embeddings and all valid processed images to be cache hits, assuming the model and feature version have not changed.
3. Change the threshold and click **Áp dụng cách nhóm mới**. This does not reread image files or run the model.
4. Restart the app and scan again to verify the persistent cache.

Cache statistics shown after re-clustering describe the last scan, not the number of inferences performed by the re-clustering operation. If files have been added, removed, or changed, use **Cập nhật thư mục** to refresh the shared source.

### 6.4. Duplicate Images, Quality Selection and Cleanup

1. Prepare **Thư mục ảnh dùng chung** once, then open **Ảnh trùng lặp** and click **Kiểm tra ảnh trùng**.
2. Review **Trùng file (SHA-256)** groups and **Cùng ảnh · Khác phiên bản** groups. The latter find whole-image variants with different resolution, encoding or compression. This checks the shared list of up to 500 discovered files, including subfolder images. Duplicate matching itself does not load or run the AI model.
3. The recommended copy is selected automatically. Cards show dimensions, format and relative sharpness. The recommendation prioritizes measured sharpness at a common scale; among copies within 10% of the best sharpness, it prioritizes pixel count, then finer JPEG quantization, then sharpness and path for ties. File size is not a quality score. You can preview the images and choose a different copy to **Giữ lại**.
4. Click **Dọn N bản trùng**. The confirmation lists the retained file and every file to move.
5. Confirm **Chuyển N tệp vào Thùng rác**, or choose **Hủy** to leave files untouched.

Cleanup rechecks each file against its own scanned SHA-256, including the retained version: visual variants need not share a hash. Every candidate is checked before any move, then rechecked immediately before its move. Changed or missing files produce an error; links and junctions are excluded. Operations retain one verified copy and use the Windows Recycle Bin, with no permanent-delete fallback. Restore moved files through Windows Recycle Bin when needed. Moving files there does not immediately free disk space. The displayed duplicate size sums the actual files selected for removal and updates when the keeper changes.

After a cleanup attempt, including partial failures, the app clears old results and automatically refreshes the shared source. The persistent SQLite embedding cache is preserved. Click **Kiểm tra ảnh trùng** again to inspect the remaining files. Failed cleanup messages remain visible. Duplicate reports stay in memory; replacing or refreshing the shared source also invalidates their cleanup session in the backend.

**Visual matching.** Decode each distinct file content once, apply EXIF orientation, and compare whole-image 128×128 samples with alpha preserved. Candidates must have aspect ratios within 1%, a 64-bit difference-hash distance of at most 10, normalized RGBA mean absolute error at most 0.025, and mean local structural similarity (SSIM) at least 0.97. Every 8×8 tile must pass color/alpha error checks and SSIM ≥ 0.65; at most 12 of the 256 tiles may be below 0.90. Every distinct version must match every other version in its group, so A–B and B–C alone never merge A and C. Exact hash buckets stay together. Matching is deterministic and conservative; these are initial heuristic thresholds, not probabilities or proof of identical pixels.

**Quality and limits.** Relative sharpness uses Laplacian energy after resizing to 512×512 and mild smoothing to reduce compression-noise bias. JPEG quantization tables provide a compression tie-break at comparable sharpness and equal resolution; non-JPEG encodings have no JPEG quantization penalty. This cannot recover the source's editing history: JPEG saved as PNG, artificial upscaling, sharpening, noise and previous compression can mislead the recommendation. Neither the largest file nor PNG is guaranteed to be the best original. Visual matches require review in the existing confirmation dialog; small edits can be missed and heavy compression can be missed as a duplicate. Crops, changed subjects, watermark edits and semantic similarity are not intended matches. Color profiles are not normalized. Animated PNG/WebP, TIFF (potentially multi-page), undecodable files, files over 128 MB and images over 40 megapixels use exact-hash matching only with an explicit warning; decoder allocations are limited to 256 MiB. There are no new AI models, dependencies or persistent caches. AI similarity groups are never automatically deleted.

**Verification.** `cargo test --lib duplicates` covers generated PNG/BMP/WebP/JPEG variants, resizing, JPEG quality preference, a larger blurred copy, changed subjects/colors/alpha/crops, EXIF orientation, non-transitive grouping, exact-only fallback and revalidation/partial failures during cleanup. These fixtures are regression tests, not an accuracy benchmark on a labeled photo collection. `desktop/scripts/smoke-duplicates.mjs` exercises the UI with a mocked Tauri bridge, using the same external Playwright/Edge setup as the retrieval smoke script.

### 6.5. Image Retrieval — Tìm ảnh giống mẫu

1. Prepare **Thư mục ảnh dùng chung**, then open **Tìm ảnh giống mẫu**. The prepared collection is shared with grouping and duplicate detection.
2. Choose **Chọn ảnh mẫu**. The reference can be outside the collection. Its preview, filename and available resolution appear in the query panel.
3. Adjust **Tìm rộng hơn → Lọc kỹ hơn** and the maximum number of images. **Tùy chọn nâng cao** exposes the exact minimum score and the three filtering modes: threshold only, Top-K only, or both. The initial settings are cosine **0.70** and at most **100** results. Top-K supports 10/20/50/100/500 and an integer custom limit of 1–500; thresholds support the full cosine range −1 to 1.
4. Optionally exclude the query path (enabled initially) and/or all files with matching SHA-256 (disabled initially). Click **Tìm ảnh**.
5. Review ranked cards, scores, duplicate badges and warnings. Click a thumbnail for a larger preview, or **Dùng làm ảnh mẫu** to search from that result.

Each candidate is compared independently with the query. For example, if B–A = 0.90, B–C = 0.85 and A–C = 0.60, querying B at 0.80 returns both A and C. The strict clustering rule that all members must meet the threshold with each other does not apply to retrieval.

Results are sorted by descending cosine, then full path for equal scores. **Đạt điều kiện** counts matches before Top-K; **Kết quả hiển thị** counts returned cards. **Ảnh đã so sánh** excludes missing/changed files and user-selected exclusions. Changing settings marks existing results as pending until another search; it does not rerun candidate inference. Thumbnails load lazily.

| Cosine score | Provisional UI label |
| --- | --- |
| ≥ 0.95 | Rất cao |
| ≥ 0.80 | Cao |
| ≥ 0.65 | Vừa |
| ≥ 0.50 | Thấp |
| < 0.50 | Yếu |

These labels and defaults have not been calibrated for your dataset. Scores are not probabilities, identity checks or confidence percentages. A displayed **1.0000** does not establish identical files; **Trùng SHA-256** is based on current file contents.

**Cache and architecture.** `folder_scan::index_folder` performs discovery and embedding extraction for both scanner and retrieval. Retrieval indexing skips clustering. `ScanSnapshot` stores paths, normalized vectors, image hashes, file metadata and the model/feature key in memory. Retrieval borrows those vectors and never searches unrelated rows from SQLite. Exact scoring costs O(N × 384); sorting costs O(M log M) for M threshold matches. There is no approximate index or additional model.

`image_retrieval::rank_candidates` is a reusable pure ranking API. `retrieve_similar_images` handles file validation and query caching. A query SHA-256 hit reuses its SQLite vector; a miss uses the existing DINOv2 engine once and saves the result. The database schema and `dinov2-small-cls-preprocess-v1:<model checksum>` key remain compatible. Model checksum validation still runs on each search, so a warm search includes disk/checksum work, not just vector comparisons; this is noticeably slower in unoptimized debug builds.

The asynchronous Tauri commands `index_image_collection` and `retrieve_similar_images` run blocking work in workers under the existing shared operation guard. `indexed_collection` exposes metadata from the same `ScanState` used by Folder Scanner. Replacing the shared source invalidates old group/search results and the duplicate cleanup session. Duplicate detection uses `ScanSnapshot::image_paths` through `scan_duplicate_paths`, without another folder walk. Duplicate cleanup clears stale views and snapshots, then the UI refreshes the shared source once. Retrieval only reads source images and writes the existing embedding cache.

**Current limits.** Shared library membership is persisted in SQLite and compatible cached results are restored after restarting. Missing/changed candidates are skipped with warnings. Update the library after adding, modifying, moving or renaming files; unchanged renamed content reuses its cached vector. Candidate freshness uses file metadata, with an additional content hash check for exact-copy claims. Strict indexing rechecks SHA-256; fast indexing can miss edits that preserve size and modification time. Concurrent external file edits are not locked. Query bytes and model checksum are rechecked during search. DINOv2's existing center crop/global embedding can miss small details and respond to background, clothing or composition rather than subject identity. JPEG, PNG, WebP, BMP and TIFF discovery follows the existing scanner; decoder/model failures are reported. Models must remain available; production model packaging has not been verified. See the [library guide](docs/UNIFIED_LIBRARY.vi.md) for indexing and management limits.

See [retrieval evaluation and measured results](docs/RETRIEVAL_EVALUATION.md) for reproducible tests and the remaining accuracy scenarios.

### 6.6. Multi-scale Embedding and Retrieval

Open **Tìm ảnh tương đồng**, index or reuse a collection, select one query, then choose **Phương pháp tìm kiếm → Multi-scale**. Standard (Global) remains the default and retains its original scoring, cache keys, exclusions and threshold/Top-K behavior. Multi-scale is exact search over the same collection, with no Global-score prefilter and no additional model.

| View | Pixels passed to DINOv2-Small |
| --- | --- |
| Global | Unchanged legacy pipeline: resize shortest side to 256 using Catmull-Rom, then integer-centered 224×224 crop. |
| Full Image | Entire image fitted into 224×224, preserving aspect ratio with integer rounding and centered RGB `(124,116,104)` letterbox padding. |
| Upper Region | Full width, first `ceil(height × 0.65)` rows, then the same letterbox pipeline. |
| Lower Region | Full width, last `ceil(height × 0.65)` rows, then the same letterbox pipeline. |

Upper/Lower overlap by about 30%; they do not imply that the subject or a face is located there. Regions are at least one pixel tall. All views use the existing RGB/CHW ImageNet normalization and produce validated, finite, L2-normalized 384-dimensional CLS vectors. Crop ratio, padding color and weighting defaults are experimental.

**Controls and previews.** Enable Full/Upper/Lower independently; Global remains available. **Xem các vùng ảnh mẫu** displays the actual 224×224 pre-normalization pixels generated by Rust, with source bounds, resized dimensions, crop and padding. The original remains in the query panel. Result cards show final score, Global score and the best permitted view pair. **Xem chi tiết điểm và vùng** opens the score table and side-by-side views. Previews read current files; re-index if files have changed since the search.

| Strategy | Exact formula / behavior |
| --- | --- |
| Global Only | Original Global-to-Global cosine. Enabled additional views are still available as diagnostics. |
| Weighted Average (multi-scale default) | Sum of same-view cosines weighted by Global/Full/Upper/Lower, initially `0.30 / 0.30 / 0.25 / 0.15`. Finite nonnegative weights are normalized over enabled, valid scores; at least one available weight must be positive. |
| Maximum Similarity | Maximum cosine over permitted pairs. Experimental high-recall option: one shared background or local region can dominate. |
| Balanced Multi-scale | `0.50 × Global + 0.30 × mean(available Full/Full, Upper/Upper, Lower/Lower) + 0.20 × best permitted non-Global pair`. Unavailable terms are omitted and remaining term weights renormalized. Custom view weights apply only to Weighted Average. |

Cross-view permits **Full↔Upper** and **Full↔Lower**, in both query/candidate directions. It does not compare Global with regional views or Upper with Lower. It affects Maximum and Balanced ranking; Weighted and Global Only show cross-view scores as diagnostics. Equal final scores sort by full path. Thresholds apply to the final score, followed by Top-K. Scores remain in `[-1,1]`; they are not identity probabilities. Missing/invalid views are reported explicitly, never filled with zero or one. Incomplete scores carry a **degraded** flag and are not equivalent to complete-view scores.

**Preparation and cache.** Press **Tìm ảnh** to generate missing views on demand, or **Chuẩn bị multi-scale cho bộ ảnh** to prepare the enabled views for the current collection without a query. Progress distinguishes cache reads, missing-view inference, scoring and sorting. The shared operation guard blocks conflicting scans, searches and cleanup. Changes to settings mark old results pending until another search.

The existing SQLite database/schema is reused without destructive migration. Global entries keep the exact old key. New keys extend it with CLS type, view identifier and `rgb-letterbox-124-116-104-catmullrom-crop65ceil-v1`; the base key already includes the model SHA-256. Cache lookup is independent per view and keyed by image content. Renames reuse vectors after re-indexing. Corrupt vectors are treated as misses and rebuilt. Changing weights, threshold or Top-K does not invalidate embeddings. Enabling a previously uncomputed view may require inference.

One lazy ONNX session is shared across all missing views in an operation. Images with misses are decoded once into memory; no temporary images or source edits are needed. Identical preprocessed views share inference and an in-memory vector. SQLite keeps independently addressable view rows. A bounded RAM cache holds up to 520 content hashes (500 images plus 20 references); it also reuses vectors across searches. Global and regional cache hits, RAM hits, new inference counts and identical-view reuse are reported separately; hits count view requests, not unique files. Search statistics cover references plus eligible candidates.

Four Float32 vectors require **6,144 raw bytes/image**, versus 1,536 for Global only: up to 4,608 additional bytes/image, excluding SQLite overhead. A cold four-view image can require four sequential inference calls (three extra if Global is cached). No unbounded parallel inference or approximate index is used. Warm searches still validate files/content and model checksums; total time includes this IO. Feature time includes candidate validation and extraction; scoring/sort timings are separate. Debug builds are significantly slower. Collection paths remain in RAM and the 500-image safeguard is unchanged.

**Example:** start with Weighted Average and all views, prepare the collection, then search from a portrait crop. Compare the same query using Standard and Balanced; inspect which regions drive high scores. Calibrate thresholds on labeled images rather than assuming the previous Global threshold has the same meaning for aggregate scores. Multi-scale does not guarantee character recognition or eliminate background/clothing false positives.

The implementation includes **Multi-scale Embedding, Multi-scale Retrieval, Cross-view Matching, Combined Similarity Scoring and Multi-reference Retrieval**. YuNet + SFace support face detection, comparison and folder grouping in a separate CLI/desktop workflow. Labeled identity assignment, feedback/Rocchio, patch matching and HNSW remain unimplemented. See [evaluation instructions and measured verification](docs/RETRIEVAL_EVALUATION.md#multi-scale-evaluation) for tests, labeled metrics and outstanding dataset scenarios.

### 6.7. Tìm ảnh bằng nhiều ảnh tham chiếu và Hybrid Fusion

Tính năng nằm trong tab **Tìm ảnh tương đồng**, hoạt động offline với DINOv2 hiện có. Không cần GPU, Python, dịch vụ cloud, model mới hoặc thay đổi schema SQLite. Giới hạn hiện tại là **500 ảnh trong thư viện và 1–20 ảnh mẫu**, chưa phải phiên bản hỗ trợ 50.000–100.000 ảnh.

1. Chọn thư mục và lập chỉ mục như trước.
2. Chọn nhiều ảnh trong hộp thoại hoặc kéo thả ảnh vào trang tìm kiếm đang mở. Dùng **Thêm ảnh mẫu**, **Xóa** hoặc **Xóa tất cả ảnh mẫu** để chỉnh tập tham chiếu. Các ảnh có thể nằm ngoài thư viện.
3. Chọn **Standard (Global)** hoặc **Multi-scale**. Với nhiều mẫu, chọn fusion; mặc định là **HYBRID**.
4. Điều chỉnh threshold/Top-K và tùy chọn loại trừ, rồi nhấn **Tìm ảnh**. Đổi fusion hoặc trọng số rồi tìm lại sẽ dùng embedding còn hợp lệ; ứng dụng vẫn kiểm tra tệp, nên đây không phải thao tác tức thời chỉ trên kết quả đang hiển thị.
5. Mỗi kết quả hiển thị điểm cuối, Max/Average/Centroid, mẫu khớp nhất và bảng điểm từng mẫu. Chi tiết multi-scale thuộc **mẫu có điểm cặp cao nhất**, không phải bảng tổng hợp các crop của mọi mẫu.
6. **Dùng làm ảnh mẫu** thay toàn bộ tập mẫu bằng ảnh kết quả; **Thêm vào ảnh mẫu** giữ các mẫu cũ. **Hủy tìm kiếm** yêu cầu worker dừng giữa các bước xử lý; bước đọc tệp hoặc suy luận đang chạy có thể cần hoàn tất trước. Embedding đã lưu được giữ lại, kết quả tìm kiếm dở dang không được công bố.

| Fusion | Cách tính |
| --- | --- |
| MAX | Điểm cao nhất trong các điểm `Si` |
| AVERAGE | Trung bình các điểm `Si`, mỗi mẫu có đóng góp bằng nhau |
| CENTROID | Cosine giữa Global của ứng viên và trung bình Global của các mẫu sau chuẩn hóa L2 |
| HYBRID | `0,50 × Max + 0,30 × Average + 0,20 × Centroid` theo mặc định |

`Si` là điểm của **một cặp ảnh** theo cấu hình Standard/Multi-scale đang chọn. Không gộp tất cả crop thành một vector. Trọng số Hybrid phải hữu hạn, không âm và có tổng lớn hơn 0; tổng khác 1 được tự động chuẩn hóa. Giao diện hiển thị trọng số chuẩn hóa và có nút đặt lại mặc định. Đây là trọng số khởi điểm, chưa tối ưu theo bộ ảnh thực tế.

**Tương thích một mẫu:** sau khi loại trùng/lỗi, nếu chỉ còn một mẫu hợp lệ, hệ thống gọi lại thuật toán single-reference tương ứng. Không áp dụng công thức Hybrid hay CENTROID để thay đổi điểm cũ; điểm, thứ tự và lọc threshold/Top-K được giữ nguyên. Việc xác thực mẫu và số lần đọc cache có thể khác luồng cũ.

**Trùng và lỗi:** đường dẫn đã chuẩn hóa được loại trùng; khi tìm, các mẫu cùng SHA-256 chỉ đóng góp một lần. Ảnh không đọc được hoặc không có Global embedding hợp lệ bị bỏ qua với cảnh báo; không còn mẫu hợp lệ thì báo lỗi. Thiếu view vùng vẫn được xử lý theo chính sách multi-scale cũ và đánh dấu điểm chưa đầy đủ. Tệp mẫu thay đổi trong quá trình tìm khiến lượt tìm thất bại để tránh dùng kết quả không nhất quán. Tùy chọn bỏ ảnh mẫu áp dụng cho mọi mẫu được chấp nhận; bỏ bản trùng SHA-256 áp dụng với bất kỳ mẫu hợp lệ nào.

**Centroid không ổn định:** nếu norm của vector trung bình ≤ `1e-6`, CENTROID báo lỗi; HYBRID bỏ thành phần centroid và chuẩn hóa lại Max/Average. Nếu hai trọng số còn lại đều bằng 0 thì báo lỗi. MAX/AVERAGE vẫn dùng được; điểm centroid được hiển thị là không có. Khi chỉ dùng Global, CENTROID và AVERAGE có cùng thứ tự lý thuyết nhưng khác thang điểm; không dùng ngưỡng cũ như một ngưỡng đã được hiệu chỉnh cho fusion mới.

Cache dùng nguyên khóa nội dung/model/view hiện có; centroid và trọng số không tạo schema mới. RAM cache giữ tối đa 520 hash. Nhiều mẫu được nạp một lần, ứng viên được duyệt một lần, và chỉ thiếu embedding mới chạy inference. Ở nhánh nhiều mẫu, một ONNX session được dùng chung cho các view thiếu. Nhánh tương thích một mẫu có thể dùng thêm session nếu lần nạp view trước gặp lỗi. Không chạy inference song song không giới hạn.

Điểm fusion không phải xác suất nhận diện đúng hoặc bảo đảm cùng nhân vật. Xem [kiểm thử, benchmark và đánh giá nhiều mẫu](docs/RETRIEVAL_EVALUATION.md#multi-reference-evaluation).

## 7. Understanding Similarity Scores

The engine extracts a normalized 384-dimensional CLS embedding from each image. Cosine similarity is calculated as the dot product of two normalized embeddings.

| Field              | Meaning                                                                                    |
| ------------------ | ------------------------------------------------------------------------------------------ |
| Reference Image    | The first assigned image in a group; not necessarily the highest-quality image             |
| Image Similarity   | Similarity to the reference image                                                          |
| Average Similarity | Mean similarity across distinct image pairs within the group                               |
| Minimum Similarity | Lowest similarity across distinct image pairs within the group                             |
| Similarity Matrix  | Pairwise cosine similarity values                                                          |
| Threshold          | Minimum similarity required between group members by the current greedy grouping algorithm |

Singleton groups have no pairwise average or minimum. The reference image is displayed with score `1.0000`. Other scores rounded to `1.0000` do not prove that two image files are identical.

The following thresholds are only starting points for experimentation:

| Threshold | Intended use                                              |
| --------- | --------------------------------------------------------- |
| 0.95      | Very strict visual similarity                             |
| 0.80      | General visual similarity grouping                        |
| 0.60      | Broader grouping with a greater risk of unrelated matches |

Calibrate these thresholds against your own dataset. DINOv2 can respond to composition, background, pose, and visual style; it is not a dedicated identity recognition or exact-copy detector.

## 8. Local Data and Project Structure

```text
image-intelligence/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── .gitignore
├── models/
│   ├── dinov2-small.onnx       # downloaded separately
│   └── face_detection_yunet_2026may.onnx # required by face_cli
├── output/                    # generated CLI CSV reports
├── src/
│   ├── lib.rs
│   ├── main.rs
│   ├── model.rs
│   ├── preprocess.rs
│   ├── embedding_cache.rs
│   ├── folder_scan.rs
│   ├── image_retrieval.rs     # exact ranking and cached query workflow
│   ├── image_retrieval/tests.rs
│   ├── face_engine/
│   │   ├── mod.rs
│   │   └── yunet.rs
│   └── bin/
│       ├── scan.rs
│       └── face_cli.rs
└── desktop/
    ├── package.json
    ├── package-lock.json
    ├── src/
    │   ├── App.vue
    │   └── components/
    │       ├── FolderScanner.vue
    │       └── ImageRetrieval.vue
    └── src-tauri/
        ├── Cargo.toml
        ├── Cargo.lock
        ├── tauri.conf.json
        └── src/
            ├── lib.rs
            ├── commands.rs
            ├── scan_commands.rs
            └── retrieval_commands.rs
```

The above tree shows the main known components, not every generated or auxiliary file. The persistent Desktop cache is stored in `embeddings.db` inside Tauri's application data directory, not in the repository. On Windows this is normally under `%APPDATA%/<app-identifier>/`; the identifier is defined in `desktop/src-tauri/tauri.conf.json`.

To locate the cache from Git Bash after the first successful scan:

```bash
find "$APPDATA" -name 'embeddings.db' 2>/dev/null
```

Build artifacts (`target/`, `node_modules/`, `dist/`), model binaries, generated CSV files, and local database files should remain outside version control. Commit dependency lockfiles for reproducible builds.

## 9. Testing and Verification

From the repository root:

```bash
cargo fmt --check
cargo check --lib
cargo test
cargo test --release
```

From `desktop/`:

```bash
npm run build
cd src-tauri
cargo check
cargo test --lib
```

The default Rust suite covers ranking, cache reuse, invalid inputs, changed/missing files, strict-scanner compatibility and collection limits without requiring an ONNX model. The real-model integration test is opt-in and uses generated images in a temporary directory:

```bash
cargo test --test retrieval_model -- --ignored --nocapture
cargo test --release --test retrieval_model -- --ignored --nocapture
cargo test --release --test multiscale_model -- --ignored --nocapture
```

Both commands require `models/dinov2-small.onnx` (or a `DINO_MODEL` environment variable pointing to it). They print actual scores and cold/warm timings, and check persistent cache reuse. Synthetic fixtures do not measure character identification accuracy.

An optional browser smoke script checks the three UI modes, exclusions, custom limit validation, preview, next-query action, busy state, errors, empty results, layout and scanner/index synchronization using a mocked Tauri bridge. Start `npm run dev` inside `desktop`, then run `node scripts/smoke-retrieval.mjs` from a second terminal there. It requires an externally installed `playwright` package and Edge (default), or set `BROWSER_CHANNEL=chromium` with Chromium installed. `PLAYWRIGHT_MODULE` can point to an existing Playwright ESM module file URL, without adding a project dependency. This script does not replace native IPC/inference tests.

Return to the repository root for CLI tests. The following manual smoke tests are also useful.

| Test | Action                            | Expected result                                        |
| ---- | --------------------------------- | ------------------------------------------------------ |
| TC01 | Run single-image inference        | Embedding size is 384                                  |
| TC02 | Compare an image with itself      | Score approximately 1.0                                |
| TC03 | Compare two valid images          | Finite cosine similarity, approximately within [-1, 1] |
| TC04 | Reverse image order               | Approximately the same score                           |
| TC05 | Pass a missing image              | File error and non-zero CLI exit status                |
| TC06 | Scan a folder from Desktop        | Progress and grouped image results                     |
| TC07 | Repeat an unchanged folder scan   | All valid images reused; zero new embeddings           |
| TC08 | Apply a different threshold       | Re-clustering without inference                        |
| TC09 | Restart app and rescan            | Persistent cache reused                                |
| TC10 | Add a previously unseen image     | New embedding for that content only                    |
| TC11 | Rename or move an unchanged image | Existing content-based embedding reused                |
| TC12 | Modify image content              | Cache lookup for the new hash; inference if absent     |
| TC13 | Expand a small group's matrix     | Symmetric pairwise scores; diagonal 1.0                |

Example CLI smoke tests:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG1"
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
./target/release/dinov2-engine.exe "$IMG2" "$IMG1"
./target/release/dinov2-engine.exe "./nonexistent-image.jpg"
echo $?
```

To measure total CLI execution time:

```bash
time ./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

The shell's `real` time includes process startup, model loading, and both images. The current CLI's `Inference time` field measures the first image only.

## 10. Troubleshooting

### `tauri` is not recognized

Run these commands inside `desktop/`:

```bash
npm ci
npm run tauri -- --version
```

If there is no lockfile, use `npm install`. If the CLI dependency itself is missing from `package.json`, restore it with `npm install -D @tauri-apps/cli@2` and review the dependency changes. No global CLI installation is necessary.

### `link.exe` not found or MSVC build errors

Install the C++ Build Tools and Windows SDK described in the prerequisites. Reopen your terminal and verify that the Rust toolchain targets MSVC.

### Model file not found or cannot be loaded

Check `models/dinov2-small.onnx` and its SHA-256. Run the CLI from the repository root. The Desktop development backend resolves the model from its source checkout using a compile-time manifest directory; do not move a built desktop executable to another machine and expect it to locate the model automatically.

### `ort-sys v2.0.0-rc.10` / `DirectML.dll` / Windows path error

If the build fails specifically with a missing destination path while copying or linking `DirectML.dll`, a workaround previously used during development is to create the expected build subdirectories before rebuilding:

```bash
cd desktop/src-tauri
mkdir -p target/debug/build/examples target/debug/build/deps
cargo build
```

Use this only for the matching error and default debug target layout. This is a workaround, not a universal fix for `ort-sys` errors. If it fails, inspect the full build log and verify native runtime downloads, compiler configuration, and the actual Cargo target directory. Avoid deleting the entire build cache as the first troubleshooting step.

### Image thumbnails do not appear

Use the application's file or directory picker. Verify that the Tauri asset protocol is enabled and that the existing dialog/asset scope and CSP configuration permit loading the selected images. Do not grant unrestricted access to all disks merely to fix preview errors.

## 11. Current Limitations and Roadmap

- The Desktop scanner currently supports up to 500 images per scan.
- Greedy all-pairs-based clustering has quadratic worst-case comparison cost and can depend on processing order.
- Similarity matrices are returned only for groups of at most 30 images.
- SHA-256 cache lookup still reads image file contents on each new scan.
- Whole-image retrieval uses DINOv2; multi-scale reuses its CLS output over four spatial views, not patch-token matching. YuNet + SFace provide a separate face workflow in the CLI and desktop.
- SFace alignment, embeddings, comparison and folder grouping are implemented; labeled identity references and identity assignment are not. Folder processing is limited to 500 images / 2,000 valid faces, with session-scoped results.
- A portable production installer and bundled model resource resolution have not been verified. Development mode from the source checkout is the supported setup in this guide.
- Planned: HNSW candidate search, scalable gallery/thumbnail caching, additional visual models, and benchmarking on larger libraries.

## 12. References

- [DINOv2](https://github.com/facebookresearch/dinov2)
- [DINOv2-Small model](https://huggingface.co/facebook/dinov2-small)
- [ONNX model conversion](https://huggingface.co/onnx-community/dinov2-small-ONNX)
- [ONNX Runtime](https://onnxruntime.ai/)
- [Rust ort 2.0.0-rc.10](https://docs.rs/crate/ort/2.0.0-rc.10)
- [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/)
- [Vue](https://vuejs.org/)
