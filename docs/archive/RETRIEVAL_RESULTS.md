# Image retrieval evaluation

> Tài liệu lịch sử từ đợt triển khai trước; không phải trạng thái hiện hành. Xem [implementation status](../development/IMPLEMENTATION_STATUS.md) và [roadmap](../development/ROADMAP.md). Các kết quả bên dưới chưa được chạy lại trong lần audit tài liệu.

Retrieval ranks every eligible image against a single query; cluster membership does not restrict results. SHA-256 verifies identical bytes. Cosine measures global embedding alignment, not probability or character identity.

**Face feature scope:** YuNet + SFace provide detection, alignment, embeddings and comparison through the CLI and desktop. Desktop also scans folders and groups images by face similarity. This is separate from the DINOv2 retrieval pipeline measured here; named identity assignment is not implemented. The results below do not measure YuNet detection accuracy or SFace identity accuracy. See the [folder grouping guide and functional verification](../features/FACE_FOLDER_GROUPING.md).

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

## Multi-reference evaluation

Phạm vi: 1–20 ảnh mẫu, tối đa 500 ảnh trong thư viện, DINOv2 CPU và cache SQLite hiện có. Chưa có cam kết về độ chính xác nhận diện chủ thể hoặc hiệu năng trên 50.000–100.000 ảnh.

### Kiểm thử có thể chạy lại

```bash
cargo fmt --check
cargo clippy --lib --tests --examples
cargo test
cargo test --release --test multireference_model -- --ignored --nocapture
cargo run --release --example benchmark_multireference -- 50
cd desktop
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --lib
cargo build --manifest-path src-tauri/Cargo.toml --features tauri/custom-protocol
# Với Vite đang chạy, Playwright và Edge đã cài:
node scripts/smoke-retrieval.mjs
```

`PLAYWRIGHT_MODULE` có thể trỏ tới file ESM của Playwright bên ngoài dependencies dự án. Browser smoke dùng IPC giả lập, bao gồm lựa chọn nhiều ảnh, thêm/xóa/xóa hết, giới hạn 20 mẫu, sự kiện drop của Tauri, bốn fusion mode, trọng số, chi tiết điểm, hủy, và hồi quy Standard/Multi-scale ở 640/1280 px.

Native smoke sử dụng `scripts/create-retrieval-fixture.mjs` để tạo PNG tổng hợp trong thư mục mới, rồi `scripts/smoke-multireference-native.mjs` với `MULTIREFERENCE_FIXTURE`, `NATIVE_CDP` (mặc định port 9237) và ứng dụng test có `APPDATA`/`WEBVIEW2_USER_DATA_FOLDER` riêng. Script kiểm tra IPC thật, ONNX, quyền xem ảnh qua asset protocol, parity một mẫu, loại trùng, fusion, hủy và tìm lại. Không chạy trên cache/thư viện thật của người dùng. Script không tự động thao tác hộp thoại chọn tệp Windows hay động tác kéo chuột từ Explorer.

Unit test dùng vector được kiểm soát và model giả; cache miss ngoài dự kiến sẽ không thể chạy ONNX. Các nhóm kiểm tra gồm:

- Một mẫu cho kết quả và thứ tự giống Standard và cả bốn strategy multi-scale, kể cả khi điểm Global khác điểm vùng.
- Công thức fusion, trọng số hữu hạn rất lớn, tổng bằng 0, giá trị âm/NaN/Infinity, centroid gần 0 và fallback.
- Threshold bao gồm biên, Top-K, thứ tự hòa điểm theo path và cache reuse khi đổi fusion.
- Mẫu trùng path/hash, mẫu hỏng/mất, số mẫu 0/21, loại trừ theo nhiều mẫu và chỉ còn một mẫu sau khi lọc.
- Hủy trong giai đoạn xử lý mẫu/tính điểm, mẫu đổi giữa lượt tìm và ứng viên mất.
- Backend chỉ hủy request ID đang chạy; thao tác cũ không hủy nhầm lượt mới.

### Đánh giá bằng tập tham chiếu có nhãn

Định dạng `references.tsv`: mỗi dòng là `group_id<TAB>reference_path`. Một group có 1–20 mẫu. Định dạng `labels.tsv`: `group_id<TAB>candidate_path<TAB>0|1`, gán nhãn mọi ứng viên theo mục tiêu của **cả tập mẫu**. Path tương đối được tính từ thư mục chứa TSV tương ứng. Dòng trống hoặc bắt đầu bằng `#` được bỏ qua.

```text
# references.tsv
character_a	queries/front.png
character_a	queries/side.png
```

```text
# labels.tsv
character_a	collection/variant.png	1
character_a	collection/unrelated.png	0
```

```bash
cargo run --release --example evaluate_multireference -- /path/to/collection references.tsv labels.tsv 10 0.70 multiscale
# So sánh cùng bộ nhãn với Global:
cargo run --release --example evaluate_multireference -- /path/to/collection references.tsv labels.tsv 10 0.70 global
```

Runner so sánh single-reference (mẫu đầu tiên trong group), MAX, AVERAGE, CENTROID và HYBRID trên cùng toàn bộ ứng viên. Không lọc trước bằng Global, threshold hay Top-K; hàm đánh giá áp dụng K/ngưỡng sau để tính Precision@K, Recall@K, AP, FPR và FNR. In mAP theo mode ra stderr. Nếu có ảnh bị bỏ qua, thiếu nhãn, trùng mẫu hoặc thiếu view thì dừng để tránh báo cáo chỉ số từ tập dữ liệu không đầy đủ. Cache đánh giá nằm cạnh labels dưới tên `*.multireference.db`.

Không chọn lại ảnh baseline sau khi đã nhìn kết quả để làm lợi cho một phương pháp. Tách dữ liệu hiệu chỉnh trọng số/ngưỡng khỏi dữ liệu đánh giá cuối. Các mode chạy tuần tự có dùng chung cache; thời gian của chúng không phải các phép đo cold độc lập. Các nhãn nhân vật, ảnh biến đổi từ cùng nguồn và ảnh chỉ giống bố cục cần được định nghĩa riêng theo mục tiêu tìm kiếm.

### Cách đọc benchmark

`benchmark_multireference` sinh 50 ảnh ứng viên 160×240 và 20 ảnh mẫu khác nội dung, trong thư mục tạm; không dùng ảnh cá nhân. Chạy các kích thước 1/3/5/10/20 mẫu, mỗi kích thước có SQLite riêng. Bật đủ bốn view và cross-view, Weighted Average bên trong, HYBRID bên ngoài, Top-20.

- `cold_regions`: Global thư viện đã được lập chỉ mục; view vùng và các mẫu chưa được chuẩn bị. Thời gian lập chỉ mục có cột riêng.
- `sqlite`: tạo lại RAM cache, tái sử dụng SQLite vừa ghi.
- `ram`: tiếp tục với RAM cache của lượt SQLite.
- `inference_including_lazy_load_ms`: thời gian callback suy luận, bao gồm nạp/kiểm tra model lần đầu khi cần. Không phải thời gian thuần ONNX kernel.
- `feature_ms`: gồm kiểm tra tệp, đọc cache, tiền xử lý và suy luận; `total_ms` còn gồm kiểm tra cuối và tạo kết quả.
- Ngoài benchmark multi-scale này, nhánh tương thích Standard một mẫu chưa có thời gian chi tiết từ API cũ: `feature_extraction_ms` chỉ đo bước chuẩn bị mẫu, `similarity_ms`/`sort_ms` bằng 0 là chưa đo riêng. UI chỉ hiển thị tổng và thời gian suy luận cho nhánh đó.
- Cache hits tính theo yêu cầu view, không phải số ảnh. Nhánh một mẫu còn gọi pipeline cũ để giữ parity nên có lượt đọc cache bổ sung. Hit rate = hits / (hits + embedding mới + view giống nhau dùng lại).
- `raw_vector_bytes_upper_bound`: dung lượng vector Float32 của snapshot Global cộng RAM feature ở quy mô fixture. Không phải RAM thực của toàn bộ tiến trình; ONNX, ảnh giải mã và các cấu trúc khác chiếm thêm bộ nhớ.

Benchmark tổng hợp chỉ đo hiệu năng/correctness. Chưa đủ để kết luận multi-reference cải thiện nhận diện nhân vật hoặc suy rộng lên 100.000 ảnh.

### Kết quả đo trong lần triển khai này

Windows x64, Intel Core i5-12400F, bản Rust release, ONNX dùng 4 intra-op threads. Fixture và cache độc lập cho từng kích thước; không chạy các lượt benchmark song song. Bảng dưới ghi tổng thời gian tìm kiếm, không bao gồm bước index Global trước đó (3.370–3.428 ms mỗi bộ 50 ảnh).

| Số mẫu | Ảnh ứng viên | Cold vùng (ms) | SQLite (ms) | RAM (ms) | Embedding mới ở cold | Embedding mới ở SQLite/RAM |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 50 | 10.236 | 240 | 236 | 154 | 0 / 0 |
| 3 | 50 | 10.271 | 128 | 122 | 162 | 0 / 0 |
| 5 | 50 | 11.042 | 130 | 125 | 170 | 0 / 0 |
| 10 | 50 | 12.009 | 132 | 127 | 190 | 0 / 0 |
| 20 | 50 | 14.886 | 138 | 136 | 230 | 0 / 0 |

Dấu chấm trong bảng là phân cách hàng nghìn. Cả SQLite và RAM đều đạt hit rate 100% theo cách đếm yêu cầu view. Lượt 20 mẫu dùng RAM dành khoảng 7 ms cho tính điểm; phần lớn tổng thời gian còn lại là kiểm tra/cache/I/O. Một mẫu chậm hơn các lượt nhiều mẫu đã cache vì còn đi qua pipeline tương thích cũ và kiểm tra model bổ sung. Không dùng tỷ lệ này để suy ra nhiều mẫu luôn nhanh hơn một mẫu ở dữ liệu khác.

Peak working set quan sát được của **toàn bộ tiến trình benchmark**: 240.136.192 byte, khoảng **229,01 MiB**, lấy từ `PeakWorkingSet64` khi chạy. Đây không phải mức tăng RAM riêng của fusion. Dung lượng vector Float32 ước tính cho lượt lớn nhất là 506.880 byte; ONNX và phần xử lý ảnh chiếm bộ nhớ ngoài con số đó. Các phép đo thời gian không phải SLA và có thể thay đổi theo kích thước file, ổ đĩa, cache hệ điều hành và tải máy.

Runner nhãn đã chạy trên fixture ba ứng viên (bản sao, crop trên, ảnh checkerboard khác), hai mẫu và K=2/ngưỡng 0,70. Cả single-reference, MAX, AVERAGE, CENTROID và HYBRID đều có Precision@2 = Recall@2 = AP = 1, FPR = FNR = 0. **Fixture này không chứng minh cải thiện độ chính xác**, vì baseline cũng đạt tối đa. Chưa có bộ ảnh nhân vật thực tế có nhãn để đánh giá mục tiêu đổi trang phục/nền/tư thế.

### Bản đồ thay đổi

| Nhóm | File |
| --- | --- |
| Mới: thuật toán và điều phối | `src/reference_fusion.rs`, `src/search_control.rs`, `src/multireference_retrieval.rs` |
| Mới: kiểm thử | `src/multireference_retrieval/tests.rs`, `tests/multireference_model.rs` |
| Mới: benchmark và đánh giá | `examples/benchmark_multireference.rs`, `examples/evaluate_multireference.rs` |
| Mới: kiểu frontend và native smoke | `desktop/src/multireference.ts`, `desktop/scripts/create-retrieval-fixture.mjs`, `desktop/scripts/smoke-multireference-native.mjs` |
| Sửa: tái sử dụng pipeline/cancellation/cache | `src/lib.rs`, `src/image_retrieval.rs`, `src/multiscale.rs`, `src/multiscale_retrieval.rs` |
| Sửa: Tauri commands và trạng thái | `desktop/src-tauri/src/lib.rs`, `desktop/src-tauri/src/operation_state.rs`, `desktop/src-tauri/src/retrieval_commands.rs` |
| Sửa: giao diện và browser smoke | `desktop/src/components/ImageRetrieval.vue`, `desktop/src/multiscale.ts`, `desktop/src/styles.css`, `desktop/scripts/smoke-retrieval.mjs` |
| Sửa: tài liệu | `README.md`, `docs/RETRIEVAL_EVALUATION.md` |
| Chỉ định dạng bằng rustfmt | `src/main.rs`, `src/bin/scan.rs`, `desktop/src-tauri/src/commands.rs` |
