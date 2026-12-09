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

## Công việc V1 đã xác định phạm vi

[Search Strategy Router V1](SEARCH_ROUTER_V1_PROMPT.md) là prompt triển khai riêng, trạng thái **Planned**. Chỉ điều phối Visual/Face và tái sử dụng engine/cache hiện có; giữ guard tìm kiếm/phân nhóm 500 ảnh và giới hạn 2.000 mặt ở luồng áp dụng. Visual giữ 1–20 ảnh mẫu; Face giữ một ảnh mẫu với lựa chọn nhiều mặt. Hybrid, nhiều ảnh mẫu khuôn mặt và mở rộng quy mô dành cho cập nhật sau. Mốc này không thay thế hoặc đổi số Phase trong bảng trên; lưu prompt chưa đồng nghĩa đã triển khai router.

UI workspace chung đã được bổ sung riêng: chọn ảnh → chọn Visual/Face → bấm Tìm kiếm. Xem [implementation status](IMPLEMENTATION_STATUS.md) cho kiểm chứng UI; backend router vẫn Planned.

## Các điều kiện xuyên suốt

- Giữ xử lý ảnh/metadata cục bộ, version cache rõ, không trộn vector/model không tương thích.
- Giữ ảnh nguồn trong các luồng phân tích; dọn bản trùng là ngoại lệ đã có xác nhận Recycle Bin, không có fallback xóa vĩnh viễn.
- Production cần rà soát license phân phối model, resource paths, storage ghi được, installer và upgrade trên máy sạch. Hiện chưa nghiệm thu.
- Benchmark phải ghi dataset, cấu hình, profile, cache state, inference counters, thời gian và phương pháp đo RAM. Bộ 100.004 membership bản sao tổng hợp trong handoff không chứng minh throughput 100k ảnh khác nhau.
- Không tự chạy benchmark lớn để chốt đợt tài liệu. Nghiệm thu chức năng hiện có và nghiệm thu quy mô thực là hai phạm vi riêng.

## Cập nhật roadmap

Khi có thay đổi source, cập nhật hàng tương ứng trong implementation status, test evidence và giới hạn trước khi đánh dấu mốc. Chuyển kết quả theo đợt sang archive; giữ acceptance/design decision có giá trị. Quy tắc chi tiết tại [Documentation guidelines](../DOCUMENTATION_GUIDELINES.md).
