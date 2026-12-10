# Roadmap

> Kế hoạch còn lại, đối chiếu source ngày 2026-12-09. Đây không phải cam kết tính năng đã có hoặc yêu cầu triển khai trong đợt tài liệu. [Implementation status](IMPLEMENTATION_STATUS.md) là nguồn trạng thái hiện hành.

Giữ các hướng kiến trúc và acceptance trong [roadmap gốc](../archive/IMPLEMENTATION_ROADMAP.md) cùng [đặc tả cache](../archive/UNIFIED_CACHE_SPECIFICATION.md). Bảng dưới điều chỉnh phạm vi theo code hiện có, không thiết kế thuật toán mới.

| Phase gốc | Baseline đã có trong source | Phần còn lại / điều kiện nghiệm thu |
| --- | --- | --- |
| 0 — Engines/UI | DINOv2, YuNet/SFace, alignment, compare, search/group UI | Đánh giá mặt cùng/khác identity trên ảnh thực/minh họa, native regression; CLI chưa có `embed-all`/`compare-all` |
| 1 — Cache/library | Persistent cache, membership/history/checkpoint, pause/resume/retry, clear/cleanup, streaming và pagination | Kiểm chứng tập ảnh thực khác nội dung, disk-full/permissions/crash và packaged paths; một root/library, chưa quota/eviction/retention |
| 2 — Exact search/CPU | Exact cosine, threshold/Top-K đã có trong phạm vi snapshot | Baseline quy mô lớn, bounded Top-K thay full sort nếu số đo chứng minh cần, contiguous storage/SIMD có portable fallback; không bỏ guard trước nghiệm thu |
| 3 — Face retrieval | Một ảnh query có nhiều mặt, chọn mặt, gom hit theo ảnh đã có | Ngân hàng nhiều ảnh mẫu cho cùng nhân vật; đánh giá mean/max/Top-K mean/quality fusion và reference quality trên dữ liệu có nhãn |
| 4 — Hybrid retrieval | DINOv2 và SFace là hai luồng riêng | Candidate union, score calibration/weighted fusion/RRF, missing-face fallback, quality-aware adaptive fusion sau baseline tĩnh |
| 5 — Re-ranking/evaluation | Precision@K, Recall@K, AP/mAP, FPR/FNR và TSV runners đã có | Held-out labels, calibration ngưỡng/trọng số, bounded re-ranking và so sánh recall/latency; không báo accuracy từ fixture tổng hợp |
| 6 — Face clustering | Greedy all-pairs grouping nhỏ đã có | Đánh giá DBSCAN/HDBSCAN/agglomerative, noise/unknown, incremental clustering, tránh dense matrix và false merges ở quy mô lớn |
| 7 — Identity management | Có medoid đại diện nhóm trong phiên, không phải identity lưu bền | Stable identity IDs, tên/unknown, manual assign/merge/split, representatives và bảo toàn nhãn khi rebuild cache |
| 8 — Relevance feedback | Chỉ có exclusion mặt, chưa feedback retrieval | Positive/negative feedback, undo/reset, scope/persistence và held-out evaluation chống drift |
| 9 — ANN/advanced | Chưa HNSW/patch matching/quantization pipeline | Chỉ cân nhắc sau exact baseline; đo recall/build/update/RAM, exact re-ranking/fallback, patch/tiled/dynamic scale, batching/quantization/PCA/PQ/GPU theo nhu cầu đã đo |

## Các điều kiện xuyên suốt

Kế hoạch UI riêng ngày 2026-12-10: [Phân nhóm chức năng và tổ chức lại điều hướng](FEATURE_NAVIGATION_REFACTOR.md). Tài liệu kiểm kê chức năng hiện có, đề xuất hai nhóm **Ảnh tổng thể / Nhân vật**, phân biệt trùng tên với lặp UI và chia phase P0–P5. Đây là thiết kế chưa triển khai; các phase này không thay thế hoặc đánh dấu hoàn thành các phase engine ở bảng trên.

- Giữ xử lý ảnh/metadata cục bộ, version cache rõ, không trộn vector/model không tương thích.
- Giữ ảnh nguồn trong các luồng phân tích; dọn bản trùng là ngoại lệ đã có xác nhận Recycle Bin, không có fallback xóa vĩnh viễn.
- Production cần rà soát license phân phối model, resource paths, storage ghi được, installer và upgrade trên máy sạch. Hiện chưa nghiệm thu.
- Benchmark phải ghi dataset, cấu hình, profile, cache state, inference counters, thời gian và phương pháp đo RAM. Bộ 100.004 membership bản sao tổng hợp trong handoff không chứng minh throughput 100k ảnh khác nhau.
- Không tự chạy benchmark lớn để chốt đợt tài liệu. Nghiệm thu chức năng hiện có và nghiệm thu quy mô thực là hai phạm vi riêng.

## Cập nhật roadmap

Khi có thay đổi source, cập nhật hàng tương ứng trong implementation status, test evidence và giới hạn trước khi đánh dấu mốc. Chuyển kết quả theo đợt sang archive; giữ acceptance/design decision có giá trị. Quy tắc chi tiết tại [Documentation guidelines](../DOCUMENTATION_GUIDELINES.md).
