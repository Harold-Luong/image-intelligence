# Image retrieval evaluation

Retrieval ranks every eligible image against a single query; cluster membership does not restrict results. SHA-256 verifies identical bytes. Cosine measures global embedding alignment, not probability or character identity.

## Reproducible automated checks

- `cargo test`: deterministic vector ranking and SQLite/file integration tests without a model. Covers inclusive thresholds, Top-K, combined mode, ties, negative cosine, invalid/zero/non-finite vectors, exclusions, independent A–B–C matches, query cache reuse, selected-collection boundaries, missing/changed/renamed files, model changes, scanner compatibility and the 500-image guard.
- `cargo test --test retrieval_model -- --ignored --nocapture`: real installed ONNX model, generated images and temporary SQLite database. Checks index counts, exact-copy flags, sorted scores, an external query cache miss followed by a hit, and a fresh all-cached snapshot. Does not fetch a model or alter user images.
- Use `--release` for timing. Report build profile, dataset size and cache state with every measurement. Timings include validation and checksum work. Warm retrieval still hashes the model to preserve checksum validation.
- `desktop/scripts/smoke-retrieval.mjs`: browser UI checks with mocked native responses, separate from actual Tauri/ONNX verification. Requires Vite and externally available Playwright/Edge. Screenshot output goes to ignored `output/retrieval-ui.png`.

## Qualitative dataset protocol

Use locally supplied images for which you have the necessary rights. Keep originals immutable; prepare variants in a separate evaluation folder. Select queries from outside that folder so self matches do not inflate evaluation. Record expected relevant filenames before looking at scores. Include unrelated distractors and use multiple queries for each scenario.

First run Top-500 with no threshold, then compare threshold-only and combined modes at 0.50, 0.65, 0.70, 0.80 and 0.95. These are trial values, not validated cutoffs. Record cosine, rank, SHA flag, returned count, relevant files missed and false positives. Calculate precision@K/recall@K only against manually annotated relevance. Distinguish visual resemblance from character identity in those annotations.

| Scenario | Preparation and question | Status |
| --- | --- | --- |
| Exact duplicate | Copy identical bytes; test self-path and SHA exclusions separately. | Automated generated fixture |
| Resized | Resize down; compare rank and score to the source. | Automated generated fixture |
| Upscaled | Enlarge the source with ordinary resampling. | Automated generated fixture; not AI restoration |
| Cropped | Remove borders, then test more severe subject crops. | One generated crop automated; real crops pending |
| Color-adjusted | Vary brightness, contrast, saturation and tint separately. | Generated brightness change automated; broader variants pending |
| AI-restored | Pair an original with a locally available restored output; record restoration tool/settings. | Pending supplied dataset |
| Same fictional character, different outfits | Annotate character identity and clothing variation independently. | Pending supplied dataset |
| Same fictional character, different backgrounds | Hold identity constant while backgrounds vary. | Pending supplied dataset |
| Different fictional characters, same background | Measure misleading similarity driven by shared scenery. | Pending supplied dataset |
| Different fictional characters, similar outfits | Check clothing-driven false positives. | Pending supplied dataset |
| Similar composition, different subjects | Match framing/pose with clearly distinct subjects. | Pending supplied dataset |
| Completely unrelated | Include varied subjects, styles and scenes as distractors. | Synthetic checkerboard automated; real distractors pending |

Do not report identity accuracy from the synthetic fixtures. Preserve actual scores, including unexpectedly high irrelevant matches, rather than tuning the test to force an assumed ranking.

## Actual verification — 2026-12-07, Windows x64

Initial real-model debug run: 7 indexed files (6 unique hashes), 384-dimensional DINOv2-Small. Six new embeddings and one copy cache hit. Warm re-index: seven cache hits, zero inference.

| Query original vs generated candidate | Cosine | Exact bytes |
| --- | ---: | --- |
| Copy | 1.000000 | Yes |
| Brightness-adjusted | 0.998659 | No |
| Upscaled | 0.965294 | No |
| Resized | 0.958364 | No |
| Cropped | 0.940720 | No |
| Unrelated checkerboard | 0.584484 | No |

Debug timings in that run: cold index 6,435 ms; external query 5,469 ms cold / 3,678 ms cached; warm index 4,398 ms; five warm searches 16,112 ms total. These tiny synthetic images are a correctness fixture, not a representative accuracy/performance dataset. Concurrent builds and machine load affect timings; model hashing is expensive in debug.

Release run on the same fixture: cold index **5,292 ms**; external query **1,487 ms cold / 220 ms cached**; warm index **192 ms**; five warm searches **1,358 ms total** (271.6 ms mean). Scores matched the debug run to the six displayed decimal places. This measures complete retrieval including model/query checksums and file checks, not vector arithmetic alone. It does not predict latency for 500 large original images.

Verification results:

| Check | Actual outcome |
| --- | --- |
| `cargo check --lib` | Passed |
| Core Rust suite | 36 tests passed, including 24 retrieval/index regression cases |
| Real-model integration, debug | Passed, explicitly run with `--ignored` |
| Real-model integration, release | Passed, explicitly run with `--ignored` |
| `desktop`: `npm run build` | Passed TypeScript checking and Vite production build |
| `desktop/src-tauri`: `cargo check` | Passed |
| `desktop/src-tauri`: `cargo test --lib` | 2 passed; 1 existing Recycle Bin mutation test intentionally ignored |
| `desktop/src-tauri`: `cargo build --features tauri/custom-protocol` | Passed; embedded frontend executable launched on Windows/WebView2 |
| Browser smoke | Passed modes, exclusions, limits, busy guard, preview, next query, error/empty states, 640/1280 px widths and shared-index invalidation; no JavaScript errors |
| Native IPC smoke, isolated cache | Passed real ONNX indexing of 3 generated files, SQLite query cache hit, SHA exclusion and Top-K; collection rendered in native UI |
| Native dialog/UI follow-up | Native selection/search displayed 5 results with 5 loaded thumbnails and no error alert. The fixture-specific automation expected 2 results and failed after the selected collection changed; this is not reported as a passing full native UI test. |

On this machine the first fresh `ort-sys` debug build failed because generated `target/debug/build/examples` and `target/debug/build/deps` directories were absent. Creating those output directories allowed the existing cached runtime to build without dependency changes. The release equivalents were also created. If a fresh Windows build reports the same `copy_libraries` path-not-found error, create those two directories under the affected Cargo target/profile and retry.

Full-repository `cargo fmt --check` reports pre-existing formatting differences in untouched `src/bin/scan.rs`, `src/main.rs`, `src/model.rs` and `src/preprocess.rs`. Modified/new Rust sources are formatted individually. No unrelated formatting changes were applied.
