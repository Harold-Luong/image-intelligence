# Image Intelligence — Implementation Roadmap

> Tài liệu lịch sử từ đợt triển khai trước; không phải trạng thái hiện hành. Xem [implementation status](../development/IMPLEMENTATION_STATUS.md) và [roadmap](../development/ROADMAP.md). Các kết quả bên dưới chưa được chạy lại trong lần audit tài liệu.

> Living project document. Store this file at `docs/IMPLEMENTATION_ROADMAP.md` in the repository. Update it after every implementation task. This is the proposed roadmap, not a verified audit of the latest source code.

> Living project document. Store this file at `docs/IMPLEMENTATION_ROADMAP.md` in the repository. Update it after every implementation task. This is the proposed roadmap, not a verified audit of the latest source code.

## 1. Project objectives

- [ ] Manage and search local libraries of 50,000–100,000+ images.
- [ ] Support visual similarity, exact/near duplicates, character retrieval, and identity grouping.
- [ ] Support real photographs, fantasy characters, AI-generated images, illustrations, group photos, landscapes, animals, and objects.
- [ ] Keep all processing offline and CPU-compatible, with Rust, ONNX Runtime, SQLite, Tauri 2, Vue 3, and TypeScript.
- [ ] Protect original source images and keep existing functionality compatible.

### AI models

| Model | Responsibility | Output |
|---|---|---|
| DINOv2-Small | Visual similarity | 384-dimensional embedding |
| YuNet | Face detection | Bounding boxes, confidence, five landmarks |
| SFace | Face recognition | 128-dimensional embedding |

## 2. Status conventions and update rules

- `[x]` = implemented and verified to the extent described in the evidence.
- `[ ]` = planned, pending verification, or incomplete. For partial progress, record the details in the progress log.
- The current baseline reflects earlier CLI tests and user reports, not a fresh repository audit. Reconcile all statuses with actual code and tests before beginning work.
- Do not mark a task complete solely because code was written or a build succeeded. Record relevant test evidence and remaining limitations.
- Keep this file under version control; do not commit generated caches, embeddings, thumbnails, personal paths, or private image data.
- Preserve completed tasks and change history; add newly identified work under its appropriate phase.
- Complete and verify each phase before moving on unless the user explicitly changes priorities.

## 3. Phase overview

| Phase | Scope | Initial status |
|---|---|---|
| 0 | AI engines and Face Intelligence UI | Core CLI verified in part; audit UI and remaining tests |
| 1 | Unified AI Cache & Incremental Indexing | Implemented core cache/library/management; real-data scale acceptance pending |
| 2 | Exact Vector Search, Top-K, CPU optimization | Planned |
| 3 | Face Retrieval & Multi-reference Face Retrieval | Planned |
| 4 | Hybrid Retrieval, RRF, Adaptive Fusion | Planned |
| 5 | Re-ranking & Retrieval Evaluation | Planned |
| 6 | Face Clustering | Planned |
| 7 | Identity Management & Representatives | Planned |
| 8 | Relevance Feedback | Planned |
| 9 | HNSW & Advanced Optimization | Conditional on benchmark |

## Phase 0 — Existing AI engines and UI

### Visual engine
- [x] DINOv2-Small ONNX inference and normalized 384-dimensional embeddings (previously reported working).
- [x] DINOv2 embedding cache (previously reported working).
- [x] Duplicate detection, grouping and visual retrieval (previously reported working at a basic level).
- [ ] Audit exact/near-duplicate behavior, folder scan, multi-scale retrieval, multi-reference retrieval, reference fusion, search control, evaluation and CSV export; preserve existing implementations and test coverage.

### Face engine
- [x] YuNet ONNX inference and facial landmarks (CLI evidence).
- [x] Multi-scale detection and Global NMS (CLI evidence; not proof of detection accuracy).
- [x] Face alignment, 112 × 112 (previously reported working).
- [x] Face thumbnail generation, 256 × 256 (user confirmed).
- [x] SFace 128-dimensional embedding and L2 normalization (CLI output: size 128, norm 1.000000).
- [ ] Verify cosine comparison on same-image, same-character and different-character pairs; evaluate fantasy-specific failure modes.
- [ ] Verify SHA-256 artifact storage and configuration-aware compatibility.
- [ ] Audit dynamic detection and recognition thresholds, `embed-all`, `compare-all`, shared config and structured results; implement only missing prerequisites.

### Desktop UI
- [ ] Audit Face Intelligence navigation and Detection / Gallery / Embedding / Comparison views.
- [ ] Verify bounding box and landmark overlays, image selection, thumbnail and aligned previews, embedding inspector, similarity matrix, manual false-positive exclusion, and Tauri command integration.
- [ ] Verify independent runtime sliders: detection (initial 0.60, range 0.30–0.95) and recognition (experimental 0.363, range 0–1).
- [ ] Verify direct Rust backend calls, asynchronous safety, lazy model loading and session reuse.
- [ ] Preserve existing CLI and DINOv2 UI functionality.

**Gate:** verify the existing baseline and close any Phase 0 gaps required by Phase 1. Full identity accuracy is not established by successful inference alone.

## Phase 1 — Unified AI Cache & Incremental Indexing

The scoped specification in [UNIFIED_CACHE_IMPLEMENTATION.vi.md](UNIFIED_CACHE_SPECIFICATION.md) supersedes the original checklist below. Persistent inference caches, shared library membership, scan checkpoints/history, pause/resume/retry, model-specific clearing, orphan cleanup and paginated indexing are implemented. See [CACHE_HANDOFF.vi.md](CACHE_HANDOFF.md) for actual validation and [UNIFIED_LIBRARY.vi.md](../storage/LIBRARY.md) for usage and schema. Broad items below remain unchecked where only part of their original scope is covered; Phase 1 is not fully accepted on a large distinct-image dataset.

### 1.1 Foundation
- [ ] Audit actual repository, workspace, Rust modules, Tauri commands, Vue UI, existing database/schema, scanners, hash logic, settings, artifacts and tests.
- [ ] Reuse existing DINOv2 cache; preserve existing user databases and functionality.
- [ ] Design unified cache interface with independent model-specific validity and dependency tracking.
- [ ] Implement versioned SQLite migrations, foreign keys, unique constraints, indexes, transactional updates, and schema version tracking.
- [ ] Evaluate WAL, busy timeout, bounded transactions, prepared statements, and concurrency coordination.
- [ ] Centralize image metadata: stable IDs, locations, file size/mtime, SHA-256, dimensions, format, scan scope, processing and error status.
- [ ] Separate content identity from file location where practical; reuse identical content across paths.
- [x] Support fast change detection and optional strict content-hash verification.
- [ ] Preserve DINOv2 global/multi-scale/crop embedding compatibility and preprocessing version keys; search thresholds and fusion weights must not invalidate embeddings.
- [ ] Register DINOv2, YuNet and SFace independently with model fingerprint, input/output configuration and preprocessing/postprocessing versions; avoid hashing model files per image.
- [ ] Implement or reuse lazy model loading, thread-safe session reuse, bounded ONNX session count and model availability checks.

### 1.2 YuNet Detection Cache
- [ ] Implement persistent pre-NMS Detection Candidate Cache per image content, model, preprocessing/decoding version and effective scale.
- [ ] Start with candidate base threshold 0.30 as a configurable, benchmarkable default; record threshold coverage and completeness.
- [ ] Preserve original-coordinate bounding boxes, five landmarks, confidence, effective scale, input/original dimensions and mapping metadata.
- [ ] Preserve current resize, padding, decode and scale normalization behavior; default scale set 320/640/1280 subject to image dimensions.
- [ ] Cache decoded candidates before threshold-dependent truncation and Local/Global NMS; avoid storing full ONNX tensors unless justified.
- [ ] Reconstruct detections in the same order as direct processing: requested threshold, existing candidate limits, per-scale Local NMS, then Global NMS.
- [ ] Reuse compatible scales and infer only missing scales.
- [ ] Handle requested thresholds below cached coverage, incomplete candidates and changed preprocessing/model versions safely.
- [ ] Support candidate count/storage limits and explicit coverage tracking; never present incomplete reconstruction as complete.
- [ ] Implement Processed Detection Cache keyed by effective detection configuration, with deterministic ordering and zero-face results.
- [ ] Record hit/miss, inference and postprocessing statistics.
- [ ] Test direct vs cached reconstruction for equivalent settings, including thresholds, NMS, scale changes and truncation cases.

### 1.3 SFace Cache and Face Artifacts
- [ ] Distinguish image ID, content ID, detection run, candidate, face instance, display index and future identity ID.
- [ ] Design safe face instance keys based on compatible geometry and alignment inputs; never reuse embeddings solely by `face_001` or detection ordering.
- [ ] Implement persistent SFace cache using 128 Float32 values (512-byte BLOB, documented byte order), model fingerprint, alignment/preprocessing version, status and inference duration.
- [ ] Validate embedding dimensions, finite values, normalization and cache compatibility.
- [ ] Support zero/one/multiple faces and generate embeddings only for missing or invalid entries.
- [ ] Reuse cached embeddings during comparison; changing recognition threshold requires no model inference.
- [ ] Integrate aligned face and thumbnail storage from original image; preserve 112 × 112 and 256 × 256 dimensions respectively and existing thumbnail expansion.
- [ ] Use stable or versioned artifact paths to avoid collisions when detection configuration changes.
- [ ] Support optional aligned image persistence and on-demand regeneration; retain thumbnails by default as appropriate.
- [ ] Handle missing artifacts, staged writes, safe database completion states and reference-aware orphan cleanup.
- [ ] Keep representatives reserved for Phase 7; do not generate identity representatives now.
- [ ] Implement selective cache invalidation, rebuild, cleanup and dependency-aware model-specific clearing.

#### Cache invalidation reference

| Change | Required behavior |
|---|---|
| Recognition threshold | Reclassify scores; no inference |
| Detection threshold / NMS | Refilter compatible candidates, reconstruct detections, generate only missing face artifacts/embeddings |
| Detection scale | Reuse compatible scales, infer missing scales |
| YuNet model or detection preprocessing | Recompute affected detection cache; revalidate dependent faces/artifacts |
| SFace model/preprocessing | Recompute affected SFace embeddings |
| DINOv2 model/preprocessing/crop configuration | Recompute affected DINOv2 embeddings only |
| Alignment version | Recompute affected aligned faces and SFace embeddings |
| Thumbnail settings | Regenerate affected thumbnails only |
| Original image content | Recompute affected image-specific results |
| Rename or move | Update locations; reuse compatible content cache |
| Hybrid weights / identity names | No model cache invalidation |

### 1.4 Incremental indexing
- [ ] Reuse existing folder scanner; support one/multiple roots and optional recursion.
- [x] Support DINOv2 Only, Face Intelligence Only, and All AI Models modes.
- [x] Stream discovery, resolve metadata/hash, validate cache, run only required model operations, persist results, update progress.
- [ ] Handle new, unchanged, edited, moved, renamed, deleted, duplicate, corrupted and inaccessible files.
- [x] Store zero-face results; do not confuse a valid empty result with failed processing.
- [x] Reconcile deletions only after successful complete scan of the relevant scope; keep content referenced by other valid paths.
- [ ] Persist scan sessions, per-item outcomes, effective configuration snapshot, timestamps, counts, timings and errors.
- [x] Support PENDING, RUNNING, PAUSED, COMPLETED, CANCELLED, FAILED, INTERRUPTED states.
- [x] Implement start, pause, resume, cancel, retry failed items, and restart recovery at safe processing boundaries.
- [x] Preserve completed work when stopping; do not claim instantaneous cancellation of active inference.
- [ ] Use bounded task queues, controlled worker concurrency and appropriate ONNX thread settings; avoid oversubscription and whole-library image buffers.
- [ ] Prevent conflicting concurrent scans or destructive cache operations.

### 1.5 Tauri and Vue UI integration
- [ ] Add Cache & Indexing navigation using existing design conventions; no unrelated redesign.
- [ ] Implement actual backend statistics: indexed files/content, detected faces, embeddings, candidates, thumbnails, cache size, hit rate and failures.
- [ ] Model Status: availability, loaded state, model version, cached records and storage; displaying status must not initialize models.
- [ ] Library Indexing UI: folder picker, indexing mode, recursion, incremental/force rebuild, start/pause/resume/cancel/retry.
- [ ] Show scan progress, stage, processed/skipped/failed counts, detected faces, embeddings, throughput, elapsed time and qualified ETA.
- [x] Scan History and failed-item details with retry.
- [ ] Storage breakdown for visual embeddings, candidates, processed detections, face embeddings, thumbnails, aligned images and database overhead where measurable.
- [ ] Cache validation, selective rebuild/clear and orphan cleanup with confirmation and dependency warnings.
- [ ] Settings: detection and recognition thresholds, candidate base threshold, scales, NMS, artifact policies, concurrency and scan options.
- [ ] Persist settings; distinguish inference-affecting from retrieval-only parameters; do not rescan entire library for every slider movement.
- [ ] Integrate caches into existing Face Intelligence views and comparison/embedding inspector; show cache hit/miss/recomputed/stale indicators and preserve valid manual exclusions.
- [ ] Implement Tauri commands and progress events using existing conventions; no CLI subprocess invocation; throttle events and reject stale responses.
- [ ] Resolve writable development and packaged data paths, secure local image access, path traversal protections, safe cache deletion and Git exclusions.
- [ ] Preserve ONNX model packaging; do not bundle generated user cache into installers.
- [ ] Maintain existing CLI commands and add cache/status/validation/scan debugging commands where appropriate; allow controlled bypass for benchmarks.

### 1.6 Validation, optimization and documentation
- [ ] Test cache keys, model fingerprints, config hashes, BLOB encoding, invalid values, zero faces, missing artifacts and corrupt records.
- [ ] Test candidate reconstruction, scale reuse, base threshold coverage, NMS, limits, deterministic ordering and direct inference equivalence.
- [ ] Test embedding reuse, changed landmarks, model/alignment changes and incorrect face-index association prevention.
- [ ] Test incremental scans, duplicate paths, modified files, inaccessible roots, partial scans, deleted files and interrupted recovery.
- [ ] Test UI progress, controls, model status, threshold behavior, selective clearing and regression of existing visual/face functions.
- [ ] Test recoverable error handling: missing models, invalid images, failed inference, DB contention/corruption, missing artifacts, disk space and shutdown.
- [ ] Benchmark cold and warm cache, threshold changes, SFace reuse, repeated scans and storage consumption; instrument real inference counts.
- [ ] Measure model load, decode, inference, filtering, NMS, alignment, thumbnail generation, cache lookup, DB writes and total processing separately.
- [ ] Use available datasets (100/1,000/10,000/50,000 images as feasible); report measured durations, throughput, hit/miss, inference counts and memory where measurable.
- [ ] Run Rust formatting/check/test/release build, CLI regression, frontend typecheck/lint/build and Tauri build using repository commands.
- [ ] Update README, database/cache schema documentation, invalidation matrix, CLI/UI usage, benchmark method and known limitations.

**Phase 1 acceptance gate:** existing DINOv2 cache preserved; persistent YuNet and SFace cache survives restart; covered threshold changes avoid YuNet inference; recognition threshold changes avoid both models; valid zero-face and multi-face handling; stable face associations; incremental scans skip unchanged content; safe updates for edits/moves/duplicates; missing artifacts regenerate safely; working UI progress/pause/resume/cancel/recovery; selective cache clearing; responsive offline app; original files untouched; actual test/build/benchmark evidence recorded.

## Phase 2 — Exact Vector Search, Top-K & CPU Vector Optimization

- [ ] Audit and reuse existing vector search and similarity code instead of duplicating it.
- [ ] Establish exact brute-force search baseline for normalized 384-dimensional DINOv2 and 128-dimensional SFace embeddings.
- [ ] Use dot product for valid L2-normalized vectors; validate dimensions and numeric values.
- [ ] Implement efficient Top-K selection (e.g., bounded heap or partial selection) with deterministic ties and threshold filtering.
- [ ] Avoid unnecessary full sorting and vector copies; evaluate contiguous buffers and bounded reads.
- [ ] Benchmark scalar, compiler-vectorized and optional explicit SIMD implementations; retain portable fallback.
- [ ] Test ranking equivalence, edge cases and performance with 50,000+ images/multiple embeddings per image.
- [ ] Expose timing and result limits in existing search UI as appropriate.

**Gate:** exact results remain correct; measured latency and memory justify any added optimization. Do not introduce ANN yet.

## Phase 3 — Face Retrieval & Multi-reference Face Retrieval

- [ ] Implement single-reference face retrieval using cached SFace embeddings across the selected library.
- [ ] Support one/multiple detected faces, explicit face selection and manual exclusion of false detections.
- [ ] Aggregate face-level hits into source-image results without losing matched face information.
- [ ] Display matched thumbnail, source image, cosine similarity, detection confidence and threshold status.
- [ ] Implement multi-reference retrieval for the same character using a reference bank.
- [ ] Evaluate Mean Embedding, Max Similarity, Top-K Mean and quality-weighted fusion; normalize mean vectors where applicable.
- [ ] Add reference quality controls and avoid mixing unrelated identities automatically.
- [ ] Keep query embeddings separate from persistent library content where appropriate.
- [ ] Add retrieval UI, result sorting, Top-K, threshold filtering and reference selection.
- [ ] Benchmark against a labeled same-character/different-character dataset, including fantasy and group photographs.

**Gate:** usable single- and multi-reference retrieval with measured accuracy; no automatic identity assignment.

## Phase 4 — Hybrid Retrieval, RRF & Adaptive Fusion

- [ ] Retrieve DINOv2 and SFace candidates independently and merge via candidate union.
- [ ] Avoid mandatory DINOv2 gating before SFace and avoid silently dropping images without detected faces.
- [ ] Implement visual-only, identity-only and hybrid search modes; expose experimental configurable weights.
- [ ] Implement score normalization/calibration and weighted score fusion; compare against weighted Reciprocal Rank Fusion (RRF).
- [ ] Treat missing face scores as missing data, not zero identity similarity; define and test fallback behavior.
- [ ] Evaluate face quality using resolution, sharpness, pose/landmark geometry and confidence; avoid treating confidence as an identity probability.
- [ ] Implement quality-aware adaptive fusion only after establishing static fusion baselines.
- [ ] Preserve independent scores, matched face, ranking rationale and configuration in results.
- [ ] Integrate hybrid search UI and compare modes.

**Gate:** evaluate DINOv2-only, SFace-only and hybrid on identical queries and labels. Keep weights experimental until validated.

## Phase 5 — Re-ranking & Retrieval Evaluation

- [ ] Maintain labeled evaluation datasets from early phases, with held-out test queries and real/fantasy/group/occlusion/no-face cases.
- [ ] Implement or extend Precision@K, Recall@K, mAP and latency measurements; track false positives/false negatives.
- [ ] Calibrate recognition thresholds and fusion weights using evaluation data rather than arbitrary similarity bands.
- [ ] Implement candidate re-ranking using existing embeddings and reference fusion; ensure candidate cutoffs do not unnecessarily reduce recall.
- [ ] Evaluate quality-aware ranking and optional more expensive comparisons on bounded candidate sets.
- [ ] Add benchmark reports and regression checks for ranking, latency, memory and configuration changes.
- [ ] Expose useful evaluation results in development tooling/UI where appropriate.

**Gate:** document actual accuracy/speed tradeoffs versus baseline. Expensive Patch Matching remains conditional in Phase 9.

## Phase 6 — Face Clustering

- [ ] Evaluate DBSCAN, HDBSCAN and/or agglomerative clustering against labeled face embeddings; no fixed number of identities required for density-based approaches.
- [ ] Handle unknown/noise faces rather than forcing every face into a group.
- [ ] Avoid full dense pairwise matrices for large libraries when possible; evaluate neighborhood search and memory costs.
- [ ] Prevent chain matching with cluster consistency checks, representative/reference comparisons and review of ambiguous memberships.
- [ ] Implement incremental clustering for new faces with conservative assignment and unknown fallback.
- [ ] Preserve stable face references and cluster membership history.
- [ ] Benchmark false merges, false splits, memory and runtime on real/fantasy groups.
- [ ] Add cluster review UI without automatic irreversible identity assignment.

**Gate:** clustering quality evaluated; ambiguous results can be reviewed and corrected.

## Phase 7 — Identity Management & Representatives

- [ ] Add stable identity IDs independent from face instance IDs and display indexes.
- [ ] Support unknown identities, custom names, manual face assignment, merge, split and removal from groups.
- [ ] Support multiple identities in one image and identity-based image filtering.
- [ ] Implement representative selection using face quality and medoid/centrality; allow manual override.
- [ ] Prefer database `representative_face_id` references to existing thumbnails rather than redundant copies; use `representatives/` only if justified.
- [ ] Ensure deleting/rebuilding cache does not silently lose user identity labels, selections or manual decisions; define recovery/relink behavior.
- [ ] Provide People & Characters UI, representative previews, group image counts and review actions.
- [ ] Persist identity changes and test merge/split/reassignment consistency.

**Gate:** user-controlled identity management works with stable IDs, durable labels and safe representative selection.

## Phase 8 — Relevance Feedback

- [ ] Capture positive and negative retrieval feedback, distinct from face detection exclusions and identity labels.
- [ ] Implement reference refinement or score reweighting using confirmed examples; do not change model weights implicitly.
- [ ] Support user correction, undo/reset, and persistence with clear query/identity scope.
- [ ] Evaluate feedback effects on held-out queries to detect drift or degradation.
- [ ] Integrate feedback controls into visual, face and hybrid search where appropriate.

**Gate:** measured retrieval improvement or documented tradeoff; reversible feedback behavior.

## Phase 9 — HNSW & Advanced Optimization (benchmark-driven)

- [ ] Evaluate HNSW/ANN only if exact search latency or scaling warrants it.
- [ ] Compare ANN recall against exact search; measure index build/update, latency, storage and RAM.
- [ ] Use exact re-ranking of ANN candidates and retain exact search mode/fallback where appropriate.
- [ ] Evaluate Patch Matching or local-feature matching for hard candidates, not full-library expensive matching by default.
- [ ] Evaluate adaptive threshold, multi-scale consensus, face validation and tiled detection for difficult images if error analysis warrants them.
- [ ] Evaluate dynamic scale selection, batching where models support it, and additional CPU concurrency tuning.
- [ ] Evaluate FP16/INT8 quantization and optional vector compression (PCA/PQ) only with accuracy and hardware benchmarks; preserve FP32 baseline.
- [ ] Consider additional models or GPU acceleration only in a separately approved scope after measured need.

**Gate:** introduce only optimizations with measured benefits and acceptable accuracy tradeoffs. Avoid unnecessary complexity.

## 4. Cross-cutting safety and quality requirements

- [ ] Keep all image, face and metadata processing local; no external AI API or private data telemetry.
- [ ] Never alter/delete original images or use debug-annotated images as model input.
- [ ] Validate file paths, configuration, model availability and output dimensions.
- [ ] Keep independent model invalidation and cache compatibility; do not silently mix incompatible data.
- [ ] Keep UI responsive, use bounded resources, and recover safely from errors and interruption.
- [ ] Preserve existing CLI arguments and functionality where possible; document deliberate changes.
- [ ] Verify Windows packaged application writable storage, model resources and build reproducibility.
- [ ] Document actual limitations, including fantasy-domain mismatch, missed faces, false detections and similarity not being a probability.
- [ ] Review model redistribution licenses before commercial release; record actual license findings separately.

## 5. Progress log (append after every implementation session)

| Date | Phase/task | Status | Changed files | Verification/evidence | Limitations / next action |
|---|---|---|---|---|---|
| Initial baseline | Phase 0 | Partial verification | Not audited here | Previous CLI: YuNet multi-scale/NMS; thumbnail user confirmation; SFace output 128, norm 1.000000 | Audit repository and UI; begin Phase 1 only with prerequisites verified |
| 2026-12-09 | Phase 1: persistent library and cache management | Core functionality implemented and verified | `src/library*`, `library_cli`, Tauri library commands, `LibraryPanel.vue`, native smoke/benchmark scripts and docs | 108 Rust tests; backend 4 passed/1 ignored; frontend/native builds; real-model native restart, controls and selective clear; warm inference counters all zero | Large distinct-image/production acceptance remains separate. User requested no further large-image testing. Full evidence in `CACHE_HANDOFF.vi.md` |

## 6. Implementation session report template

- Phase/sub-phase:
- Tasks completed (roadmap checklist references):
- Tasks partially completed:
- Added/modified files:
- Schema/migration or API changes:
- Commands executed and actual exit status:
- Tests passed/failed/not run and reason:
- Benchmark dataset, environment and measured results:
- Compatibility and safety verification:
- Known limitations and technical risks:
- Next task and blockers:

## 7. Coding-agent workflow

1. Read this roadmap and existing project instructions before editing.
2. Audit the repository and reconcile initial statuses against real source and test evidence.
3. Choose only the current phase/sub-phase approved by the user; identify prerequisites and reuse existing code.
4. Implement, test and benchmark as appropriate; keep changes scoped and avoid destructive migration.
5. Update this roadmap's checkboxes, phase status, progress log and known limitations based on actual evidence.
6. Update README and related technical documentation where required.
7. Report remaining work and blockers. Do not automatically start the next major phase or claim completion without verification.
