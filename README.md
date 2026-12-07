# Image Intelligence

A local AI-powered image intelligence platform for visual similarity search, duplicate candidate discovery, image clustering, and image organization, built with Rust, ONNX Runtime, Tauri, and Vue.

The current implementation uses DINOv2-Small to extract image embeddings and group visually similar images locally. Image analysis does not require a cloud AI service.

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
- Exact duplicate detection using SHA-256, with a selectable retained copy and confirmed Windows Recycle Bin cleanup.
- Standalone CLI and CSV export for folder scan results.

HNSW vector search and additional AI models are planned, not currently implemented. DINOv2 similarity alone does not establish file equality or character identity; use the separate exact-duplicate screen for cleanup.

## 1. Technology Stack

| Component           | Technology                         |
| ------------------- | ---------------------------------- |
| Core engine         | Rust (edition 2024)                |
| Inference           | ONNX Runtime via `ort` 2.0.0-rc.10 |
| AI model            | DINOv2-Small                       |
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

1. Click **Browse** and choose a local image directory.
2. Set the similarity threshold (start with `0.80`).
3. Click **Start Scan**.
4. Review scan progress, image groups, group statistics, and warnings.
5. Expand **View Similarity Matrix** to inspect pairwise scores for a supported group size.
6. Optionally hide single-image groups.

For initial testing, use a directory containing around 20–100 images. The current Desktop scanner is limited to 500 discovered images.

### 6.3. Embedding Cache and Re-clustering

The first scan stores successfully extracted embeddings in a local SQLite database. Subsequent scans can reuse these embeddings when the image content and model/feature version match.

| UI field or action | Meaning                                                                       |
| ------------------ | ----------------------------------------------------------------------------- |
| Cache Hits         | Images whose embeddings were reused during the last scan                      |
| New Embeddings     | Images whose embeddings were newly extracted and saved during the last scan   |
| Start Scan         | Discover files, check cache, infer missing embeddings, and cluster            |
| Apply Threshold    | Re-cluster the last successful scan's embeddings in RAM without new inference |

To test:

1. Scan a folder for the first time.
2. Scan it again without changing the files. Expect zero new embeddings and all valid processed images to be cache hits, assuming the model and feature version have not changed.
3. Change the threshold and click **Apply Threshold**. This does not reread image files or run the model.
4. Restart the app and scan again to verify the persistent cache.

Cache statistics shown after re-clustering describe the last scan, not the number of inferences performed by the re-clustering operation. If files have been added, removed, or changed, use **Start Scan** rather than **Apply Threshold**.

### 6.4. Exact Duplicates and Cleanup

1. Open **Ảnh trùng lặp**, choose a folder, then click **Tìm ảnh trùng**.
2. Review groups of files with matching SHA-256 content hashes. This scans subfolders, supports up to 500 image files, and does not load or run the AI model.
3. Select the copy to **Giữ lại** in each group. The first file is selected initially; check its full path before continuing.
4. Click **Dọn N bản trùng**. The confirmation lists the retained file and every file to move.
5. Confirm **Chuyển N tệp vào Thùng rác**, or choose **Hủy** to leave files untouched.

Cleanup rechecks file contents and paths. Changed or missing files produce an error; links and junctions are excluded. Operations retain one verified copy and use the Windows Recycle Bin, with no permanent-delete fallback. Restore moved files through Windows Recycle Bin when needed. Moving files there does not immediately free disk space.

Results update after each group cleanup, including partial failures. A cleanup attempt clears previous similarity/compare results to avoid showing missing files; scan again to refresh them. The persistent SQLite embedding cache is preserved. Duplicate scan results themselves stay in memory and must be scanned again after restarting the app.

This feature detects identical file content, not visually similar images. Re-encoded, resized, or metadata-modified images may have different hashes even when they look the same. AI similarity groups are never automatically deleted.

### 6.5. Image Retrieval — Tìm ảnh tương đồng

1. Open **Tìm ảnh tương đồng**. Choose **Chọn thư mục và lập chỉ mục**, or reuse the collection from a completed **Quét thư mục** scan. Indexing includes subfolders and keeps the 500-image safeguard.
2. Choose **Chọn ảnh mẫu**. The reference can be outside the collection. Its preview, path, filename and available resolution appear in the query panel.
3. Select a search mode: threshold only, Top-K only, or both. The initial settings are cosine **0.70** and at most **100** results. Top-K supports 10/20/50/100/500 and an integer custom limit of 1–500; thresholds support the full cosine range −1 to 1.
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

The asynchronous Tauri commands `index_image_collection` and `retrieve_similar_images` run blocking work in workers under the existing shared operation guard. `indexed_collection` exposes metadata from the same `ScanState` used by Folder Scanner. Replacing the index invalidates old group results; a new folder scan updates retrieval's collection. Duplicate cleanup clears stale views and snapshots. Retrieval only reads source images and writes the existing embedding cache.

**Current limits.** The collection index is not persisted as a path table: after restarting, index the folder again; unchanged content reuses SQLite embeddings. Missing/changed candidates are skipped with warnings. Re-index after adding, modifying, moving or renaming files; unchanged renamed content reuses its cached vector. Candidate freshness uses path, size, creation time and modification time, with an additional content hash check for exact-copy claims. Changes that deliberately preserve metadata can evade the general freshness check; concurrent external file edits are not locked. Query bytes and model checksum are rechecked during search. DINOv2's existing center crop/global embedding can miss small details and respond to background, clothing or composition rather than subject identity. JPEG, PNG, WebP, BMP and TIFF discovery follows the existing scanner; decoder/model failures are reported. The model must remain available at the existing development path; packaging the model for distribution is unchanged.

See [retrieval evaluation and measured results](docs/RETRIEVAL_EVALUATION.md) for reproducible tests and the remaining accuracy scenarios.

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
│   └── dinov2-small.onnx       # downloaded separately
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
│   └── bin/
│       └── scan.rs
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
- DINOv2 is the only integrated AI model at present.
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
