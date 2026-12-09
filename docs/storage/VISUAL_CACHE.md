# Cache embedding DINOv2

> Đối chiếu [embedding_cache.rs](../../src/embedding_cache.rs), [multiscale.rs](../../src/multiscale.rs), [library/engine.rs](../../src/library/engine.rs) ngày 2026-12-09.

SQLite `embeddings.db` dùng WAL, busy timeout 5 giây. Bảng `embeddings` có `image_hash`, `model_key`, `dimensions`, `vector`; primary key `(image_hash, model_key)`. Vector là 384 Float32 little-endian (1.536 byte), kiểm tra chiều, hữu hạn và L2 norm; dữ liệu hỏng thành cache miss.

Global giữ khóa `dinov2-small-cls-preprocess-v1:<model SHA-256>`. Regional view thêm loại CLS/view và version `rgb-letterbox-124-116-104-catmullrom-crop65ceil-v1`; không cần đổi schema để thêm view. Các view được tra độc lập theo content hash. Chi tiết vòng đời view và bộ đếm tại [multi-scale](../algorithms/MULTISCALE_RETRIEVAL.md).

| Thay đổi | Ảnh hưởng |
| --- | --- |
| Nội dung ảnh | Hash mới; chỉ dùng lại nếu nội dung đó đã có cache |
| Đổi tên/di chuyển/bản sao | Cập nhật membership; nội dung giống tái sử dụng vector |
| Model hoặc preprocessing/view version | Khóa mới, không trộn vector cũ |
| Threshold, Top-K, fusion, trọng số vùng | Không invalidate embedding |
| Bật view chưa tính | Tạo phần còn thiếu |
| Clear DINOv2 | Xóa cả Global/regional rows; giữ face cache và membership |

`Cache Hits`/`New Embeddings` của nhóm phản ánh lượt chuẩn bị nguồn trước đó; nhóm lại không inference. Cache hit không đồng nghĩa không I/O: retrieval xác minh file/model, strict indexing hash lại byte. Library fast mode dùng size/mtime, có giới hạn bỏ sót thay đổi giữ nguyên cả hai.

Không có quota/eviction SQLite tự động. Giới hạn `FeatureMemory` 520 hash chỉ áp cache RAM, không giới hạn row SQLite. Storage/membership/data root và thao tác clear xem [Library](LIBRARY.md); cache model mặt xem [Face cache](FACE_CACHE.md). So sánh trực tiếp hai ảnh và CLI `scan` chưa dùng cache này.
