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

## Multi-scale evaluation

Multi-scale is an experimental retrieval extension. The current implementation adds four CLS views and exact scoring; it does not establish character identity. The real-world scenario rows above remain pending. Uniform or low-information crops can still produce valid model vectors: no calibrated information-content filter or subject detector is included.

### Labeled evaluation runner

Create a UTF-8 TSV with **no header**, one `query_path<TAB>candidate_path<TAB>0|1` per row. Paths are relative to the TSV directory (absolute paths also work). `1` means relevant to that query; `0` means irrelevant. Use external queries, include every indexed candidate for every query, and include both positive and negative examples. Lines starting with `#` and empty lines are ignored. Duplicate, incomplete or inconsistent labels are rejected rather than silently changing the denominator.

```text
queries/portrait.png	collection/full-body.png	1
queries/portrait.png	collection/unrelated.png	0
```

From the repository root:

```bash
cargo run --release --example evaluate_multiscale -- /path/to/collection /path/to/labels.tsv 10 0.70
```

The runner compares **Global, Full-only, Weighted, Maximum and Balanced** against the same exhaustive collection and labels. Full-only isolates the effect of the letterbox pipeline from the legacy center crop. It prints per-query precision@K, recall@K, average precision, false-positive/false-negative rates at the supplied threshold, total time, multi-scale feature/scoring time, cache-hit rate and new embedding count. It prints mean AP across queries to stderr. Raw rankings are never prefiltered by Global score. The CLI leaves source images unchanged and uses a separate `labels.embeddings.db` beside the TSV.

Precision@K uses `min(K, collection size)` as its denominator; recall and AP use all labeled relevant candidates. FPR/FNR use the score threshold independently of Top-K. FPR is `NA` when no negative labels exist. Queries with no positive labels are rejected. For Standard, feature/scoring timing and combined cache-hit rate are `NA` because that API does not expose these counters; total time and query inference count remain available. Multi-scale hit rate is hits divided by (hits + new inference + identical-view reuse); all counters count requested views, including query and duplicate-content reuse.

Run twice and record build profile, dataset, cache state and machine load. The first scorer to request a view may pay its cold cost; later scorers reuse it. Do not compare these sequential timings as independently cold runs. Keep the same relevance annotations and threshold policy across comparisons. Add independently labeled restored images, character/background/outfit/pose variants and hard negatives before making accuracy claims. The crop ratio, padding strategy and weights have not been optimized on a representative dataset.

### Automated checks and implementation map

```bash
cargo check --lib
cargo test
cargo test --release --test multiscale_model -- --ignored --nocapture
cd desktop
npm run build
# With Vite running and an external Playwright installation:
node scripts/smoke-retrieval.mjs
cd src-tauri
cargo check
cargo test --lib
```

- `src/preprocess.rs`, `src/model.rs`: share the unchanged legacy Global pixels/normalization and reuse the ONNX session for preprocessed tensors.
- `src/multiscale.rs`, `src/embedding_cache.rs`: view geometry/rendering, real PNG previews, independent versioned cache keys, partial hits, bounded RAM reuse and identical-view inference deduplication. The old schema already supports multiple keys per hash, so no destructive migration or new schema is necessary.
- `src/multiscale_similarity.rs`: validated same/cross-view comparisons, four aggregation strategies, actual normalized weights, missing-view diagnostics and degraded scoring.
- `src/multiscale_retrieval.rs`, `src/image_retrieval.rs`: shared collection/exclusions, content freshness checks, deterministic ranking, progress, preparation and optional response details. Standard JSON and its Tauri command remain compatible.
- `desktop/src-tauri/src/retrieval_commands.rs`, `lib.rs`: guarded worker commands and reusable feature memory. Preview decoding also runs outside the UI thread.
- `desktop/src/components/ImageRetrieval.vue`, `MultiScaleViews.vue`, `desktop/src/multiscale.ts`, `styles.css`: selection, scoring controls, cache statistics, actual view previews and score breakdown.
- `src/multiscale/tests.rs`, `tests/multiscale_model.rs`: geometry, baseline parity, normalized embeddings, partial/corrupt caches, model/content changes, missing views, aggregation, exclusions and cold/warm operation.
- `src/retrieval_evaluation.rs`, `examples/evaluate_multiscale.rs`: labeled metrics and reproducible comparisons.
- `desktop/scripts/smoke-retrieval.mjs`: mocked bridge UI regression and multi-scale interaction checks. `smoke-multiscale-native.mjs` separately attaches to a test WebView2 app to exercise actual IPC/ONNX/cache/PNG previews; it requires an isolated synthetic fixture via `MULTISCALE_FIXTURE`, an app launched with isolated `APPDATA` and `WEBVIEW2_USER_DATA_FOLDER`, and a local CDP endpoint (`NATIVE_CDP`, default port 9236). It does not automate real OS picker interaction.

### Measured synthetic comparison — 2026-12-07, Windows x64

Release real-model fixture: one external 200×320 generated query, four candidates (exact copy, resized image, upper crop and unrelated checkerboard). The first three are labeled relevant only for this synthetic transformation test.

| Candidate | Global cosine | Weighted multi-scale |
| --- | ---: | ---: |
| Exact copy | 1.000000 | 1.000000 |
| Resized | 0.998232 | 0.993622 |
| Upper crop | 0.996792 | 0.938622 |
| Unrelated checkerboard | 0.572761 | 0.619729 |

Both modes measured precision@3 = 1, recall@3 = 1, AP (and single-query mAP) = 1, FPR = 0 and FNR = 0 at threshold 0.70. This fixture shows **no accuracy improvement**. The unrelated image's aggregate score increased, and the crop's score decreased. These observations must not be hidden or generalized to character retrieval.

Cold multi-scale search took **2,504 ms**, with 12 new regional embeddings and zero new Global embeddings. A subsequent Balanced search took **222 ms**, with 20 RAM view hits and zero inference. Global Only matched Standard scores and ordering exactly. Preparing from a new memory cache reused SQLite without inference. Changed/missing candidates were skipped with warnings; SHA exclusions and Top-K passed. These times include checksum/file validation and are from a tiny synthetic collection, not a 500-image benchmark; concurrent development activity can affect them.

A second CLI smoke run used one synthetic query and three candidates (copy, upper crop, unrelated color/shape image), with K=2 and threshold 0.70. All five scorers had precision@2, recall@2 and AP of 1, but **Full-only and Maximum had FPR=1** on the single negative; Global, Weighted and Balanced had FPR=0. This demonstrates why neither letterboxing nor maximum regional similarity is assumed to improve accuracy automatically. This tiny diagnostic is not a statistically representative benchmark.

| Verification | Actual result |
| --- | --- |
| Core `cargo check --lib` and `cargo test` | Passed; 52 unit/regression tests. Model integration tests are opt-in. |
| Release `multiscale_model` with `--ignored` | Passed actual ONNX extraction, normalization, cache reuse, baseline parity, preparation, exclusions and freshness checks. |
| `npm run build` | Passed TypeScript and Vite (invoked as `npm.cmd` under PowerShell). |
| Tauri `cargo check`, `cargo test --lib` | Passed; 2 backend tests passed, existing Recycle Bin mutation test intentionally ignored. |
| Tauri `cargo build --features tauri/custom-protocol` | Passed; Windows/WebView2 application launched with isolated test cache/profile. |
| Browser smoke | Passed Standard regressions, four multi-scale scorers, view controls, weight validation/reset, pending settings, PNG preview plumbing, score table, preparation and 640/1280 px layout; no JavaScript errors. Uses mocked IPC. |
| Native smoke | Passed actual IPC, ONNX, Global parity, SQLite/RAM reuse, prepare, SHA exclusion, Top-K, four PNG previews and progress. Debug cold/warm search: 6,905 / 2,535 ms on the separate three-image fixture. OS picker interaction is not covered. |
| Labeled evaluation CLI | Executed successfully for all five scorers on the second synthetic fixture; metrics reported above. |
| Formatting | Changed Rust files pass targeted rustfmt. Whole-repository `cargo fmt --check` still reports pre-existing differences in untouched `src/main.rs` and `src/bin/scan.rs`; it is not reported as passing. |
| `git diff --check` | Passed. |
