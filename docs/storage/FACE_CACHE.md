# Face Embedding Cache và quét mặt tăng dần

> Mô tả implementation; đối chiếu mã nguồn ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

Nguồn: [cache.rs](../../src/face_engine/cache.rs), [processing.rs](../../src/face_engine/processing.rs), [folder.rs](../../src/face_engine/folder.rs), [FaceCacheStatus.vue](../../desktop/src/components/FaceCacheStatus.vue). Migration/query SQL trong `cache.rs` là nguồn chi tiết cột và constraint.

Desktop tự dùng cache bền vững khi phát hiện, so sánh, tìm nhân vật và nhóm khuôn mặt. Không cần thao tác bật cache. Ở cuối màn **Khuôn mặt**, mở **Dữ liệu đã lưu và kiểm tra tệp → Thống kê kỹ thuật về bộ nhớ đệm** để xem số bản ghi và bộ đếm thực thi mô hình của phiên hiện tại. Checkbox **Kiểm tra kỹ nội dung tệp mỗi lần quét** vẫn dùng SHA-256 (nhãn UI cập nhật ngày 2026-12-10).

## Dữ liệu và khóa

Database dùng chung file `app_data_dir/embeddings.db` với DINOv2, không thay đổi bảng `embeddings` hiện có. Migration riêng trong `ai_cache_migrations`, component `face`, version 1.

| Bảng | Nội dung |
| --- | --- |
| `face_candidates` | Candidate YuNet chưa top-K/NMS, base threshold, count, Float32 little endian và checksum |
| `face_processed` | Kết quả theo hash nội dung/model/config, gồm kết quả 0 mặt; JSON có checksum |
| `face_vectors` | Khóa aligned input + model/preprocess SFace, vector 128 Float32 (512 byte), checksum |
| `face_locations` | Đường dẫn chuẩn hóa, size/mtime stamp, hash nội dung |
| `face_exclusions` | Loại trừ thủ công theo đường dẫn và aligned input |
| `ai_settings` | Thiết lập kiểm tra SHA-256 |

Artifacts ở `app_local_data_dir/faces/cache-v1/{aligned,thumbnails}/<prefix>/<key>.png`; phiên tạm nằm riêng trong `faces/sessions`. Đóng phiên hoặc thay kết quả không xóa artifacts bền vững. CLI mặc định dùng `data/embeddings.db` và `data/faces/cache-v1`, có thể truyền thư mục cache riêng.

YuNet fingerprint gồm SHA-256 model; khóa candidate còn có hash ảnh, phiên bản decode/orientation/tiền xử lý và kích thước resize thực tế. Candidate trước NMS có base 0.30; xử lý lại giữ stable sort, top 5.000 từng scale, local NMS, global NMS. Cache chỉ lưu trọn bộ candidate, giới hạn 400.000 candidate/set; vượt hạn mức thì dùng kết quả trực tiếp, không lưu bản thiếu.

SFace gắn với hash ảnh, landmarks chính xác và phiên bản căn chỉnh; không dùng chỉ số mặt. Thay model SFace không làm mất cache YuNet. Thumbnail dùng khóa bbox/expansion/resize riêng. Blob sai kích thước, checksum, giá trị không hữu hạn hoặc norm không phù hợp bị coi là miss.

## Cập nhật tăng dần

- Fast mode so size + mtime để tra hash đã biết, rồi dùng lại kết quả phát hiện và vector tương thích.
- Bật **Kiểm tra lại nội dung file khi quét (SHA-256)** để đọc/hash lại ảnh. Thiết lập lưu qua lần mở ứng dụng.
- File mới/đổi tên/bản sao được hash và có thể dùng lại dữ liệu cùng nội dung; file thay đổi chỉ xử lý dữ liệu mới.
- Kết quả không có mặt vẫn là cache hit. Lỗi đọc ảnh hoặc tạo crop không được đánh dấu thành công.
- Crop bị mất/hỏng được tạo lại từ ảnh gốc; vector tương thích vẫn được dùng lại.
- Hủy lượt quét giữ các bản ghi đã hoàn tất. Thư viện dùng chung bổ sung checkpoint, tạm dừng/tiếp tục và lịch sử quét bền vững; xem [hướng dẫn thư viện](LIBRARY.md).

Fast mode không phát hiện được thay đổi giữ nguyên size và mtime; dùng strict mode khi cần. `face_locations` là danh mục cache; membership nằm riêng trong các bảng `library_*`, chỉ được thay thế sau lượt cập nhật hoàn tất.

## Khi thay cấu hình

| Thay đổi | Xử lý |
| --- | --- |
| Ngưỡng so sánh | Không chạy mô hình |
| Ngưỡng phát hiện trong coverage | Lọc/NMS lại candidate; chỉ tính SFace cho aligned input chưa có vector |
| NMS | Dùng lại candidate, xác định lại mặt được giữ |
| Scale | Chạy YuNet cho độ phân giải còn thiếu |
| YuNet/model decode | Khóa candidate/detection mới |
| SFace/preprocess | Khóa vector mới |
| Nội dung ảnh | Khóa nội dung mới; không xóa dữ liệu của bản sao khác |

Không thay ngưỡng mặc định: tìm/nhóm mặt 0.50, so sánh thủ công/CLI 0.363. Model fingerprint được ghi nhớ theo metadata trong phiên; sau khi thay model nên cập nhật lại thư viện.

## CLI và benchmark

```powershell
cargo run --release --bin face_cli -- scan-faces "D:\images" "data"
cargo run --release --bin face_cli -- scan-faces "D:\images" "data" --strict
cargo run --release --bin face_cli -- cache-status "data"
cargo run --release --example benchmark_face_cache -- "D:\images" output/face-cache-benchmark.json
```

Các lệnh CLI detect/align/embed/compare cũ giữ nguyên và vẫn chạy trực tiếp. Benchmark lấy tối đa 3 ảnh nguồn, sao chép/chuẩn hóa vào thư mục tạm riêng, thêm bản sao, ảnh trống và ảnh hỏng; không chỉnh ảnh nguồn. Benchmark kiểm tra cold, warm sau khi tạo lại session, đổi threshold và bổ sung scale; so bbox/landmarks/confidence với inference trực tiếp.

## Giới hạn hiện tại

- UI snapshot tìm/nhóm có giới hạn 500 ảnh/2.000 mặt và được dựng lại từ membership/cache đã lưu. Các màn dùng cùng thư viện với DINOv2; khôi phục cache hợp lệ không chạy YuNet/SFace.
- Warm cache vẫn kiểm tra/có thể decode các crop nhỏ để nhận biết artifact bị hỏng. Không đồng nghĩa mọi I/O bị loại bỏ.
- Đã có clear theo model và cleanup artifact mồ côi có xác nhận. Chưa có quota/eviction tự động; benchmark ảnh trùng tổng hợp không thay thế kiểm chứng trên 50k–100k ảnh thực khác nhau.
- Kết quả SFace trên ảnh minh họa chưa được hiệu chỉnh/đánh giá danh tính. Cache chỉ bảo toàn tính toán đã có.

Hợp đồng thiết kế gốc được giữ ở [đặc tả cache lịch sử](../archive/UNIFIED_CACHE_SPECIFICATION.md); đây không còn là danh sách công việc chưa triển khai. Xem [implementation status](../development/IMPLEMENTATION_STATUS.md) cho trạng thái hiện hành và [cache handoff](../archive/CACHE_HANDOFF.md) cho kiểm chứng theo đợt.
