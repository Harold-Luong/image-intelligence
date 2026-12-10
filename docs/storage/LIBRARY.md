# Thư viện AI lưu bền

> Mô tả implementation; đối chiếu mã nguồn ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

Nguồn: [library.rs](../../src/library.rs), [index engine](../../src/library/engine.rs), [maintenance](../../src/library/maintenance.rs), [commands](../../desktop/src-tauri/src/library_commands.rs), [LibraryPanel.vue](../../desktop/src/components/LibraryPanel.vue). SQL trong `LibraryStore::open` là nguồn chi tiết cột, index và trigger.

## Sử dụng

Màn **Thư viện ảnh dùng chung** lưu danh sách ảnh qua các lần mở ứng dụng. Thanh thư viện mặc định thu gọn (UI cập nhật 2026-12-10); nhấn **Quản lý thư viện → Tùy chọn phân tích** để chọn **Ảnh và khuôn mặt**, **Chỉ nội dung ảnh** hoặc **Chỉ khuôn mặt**, rồi chọn thư mục. Quét thư mục một lần để các màn tìm ảnh, nhóm ảnh, kiểm tra bản sao và tìm khuôn mặt dùng cùng membership đã lưu. **Thu gọn** chỉ ẩn phần quản lý, không hủy lượt quét; tiến độ và nút tạm dừng/hủy vẫn hiện.

- **Cập nhật thư viện** duyệt lại thư mục, phát hiện ảnh thêm/xóa và dùng lại inference cache tương thích.
- **Tạm dừng / Hủy lượt quét** có hiệu lực giữa các ảnh; không ngắt ngang inference đang chạy. Dữ liệu đã ghi vẫn được giữ.
- **Lịch sử → Tiếp tục** dùng cấu hình của lượt cũ và kiểm tra lại file/model. Nếu discovery đã hoàn tất, tiếp tục trên danh sách của lượt đó; muốn tìm ảnh mới thêm vào thư mục, chạy một lượt cập nhật mới.
- **Thử lại phần thiếu/lỗi** tạo lượt mới với danh sách cũ; xác minh lại các mục và chỉ chạy mô hình khi cache tương ứng thiếu/không hợp lệ. Lịch sử lỗi trước vẫn được giữ.
- **Chi tiết** hiển thị riêng trạng thái nội dung ảnh, phát hiện mặt và embedding mặt; hỗ trợ lọc lỗi và phân trang 100 mục.
- Lượt mới chỉ thay membership đang dùng sau khi hoàn tất discovery và xử lý danh sách. Hủy, mất quyền đọc thư mục hoặc lỗi điều phối giữ membership của lượt thành công trước. Lỗi riêng từng ảnh được ghi rõ, không ngăn các ảnh còn lại được sử dụng.

Khi mở ứng dụng, lượt `pending/running/discovering` còn dở chuyển thành `interrupted`. Người dùng chủ động nhấn **Tiếp tục**; ứng dụng không tự chạy mô hình lúc mở màn thống kê.

## Dữ liệu và phiên bản

Vẫn dùng `embeddings.db`, không xóa bảng DINOv2 hoặc database người dùng. Migration component `library` phiên bản 2 bổ sung:

| Bảng | Vai trò |
| --- | --- |
| `libraries` | `library_id` ổn định theo đường dẫn chuẩn hóa và lượt membership được công bố |
| `library_scans` | Cấu hình, trạng thái, thời điểm bắt đầu/cập nhật, yêu cầu dừng và bộ đếm |
| `library_items` | Đường dẫn, size/mtime stamp, hash, kết quả từng công đoạn và lỗi theo lượt |
| `library_settings` | Thư viện đang chọn |

Mỗi lượt là một generation riêng. Bản ghi lịch sử không bị ghi đè bởi lượt retry. Hai đường dẫn cùng nội dung vẫn có hai membership nhưng dùng chung inference cache. Đổi nội dung một bản sao không xóa cache của bản sao còn lại.

Phiên bản 2 chuyển bộ đếm tiến độ sang cập nhật bằng SQLite trigger trong cùng transaction với item; xem tiến độ không quét lại toàn bộ bảng. Migration từ phiên bản 1 tính lại bộ đếm và giữ nguyên lịch sử. Migration dùng giao dịch ngắn với write lock từ đầu; mở kết nối vào schema hiện hành chỉ đọc phiên bản, tránh tranh chấp khi gửi lệnh tạm dừng/hủy.

Fast mode dùng size + mtime; SHA-256 strict mode xác minh lại byte nguồn. DINOv2 tiếp tục dùng decode/tiền xử lý cũ, không đổi khóa orientation một cách âm thầm. Dữ liệu đưa vào inference thị giác được decode từ đúng byte đã hash. Face cache giữ quy tắc orientation đã version hóa riêng.

## Dung lượng và quản lý

Phần nâng cao báo số vector, candidate/detection sets, kích thước DB/WAL/SHM, aligned images, thumbnails và tình trạng file model; không tạo ONNX session khi xem thống kê.

| Thao tác có xác nhận | Phạm vi |
| --- | --- |
| Xóa DINOv2 | Bảng vector thị giác, kể cả các view; giữ face cache |
| Xóa YuNet | Candidate và processed detections; giữ SFace vectors và quyết định loại trừ |
| Xóa SFace | Vector mặt; giữ detection, ảnh căn chỉnh và thumbnails |
| Dọn cache mồ côi | Chỉ file có tên khóa sinh tự động bên trong cache root đã xác minh, không được processed detection nào tham chiếu |

Cleanup không theo symlink, không xóa thư mục nguồn và dừng nếu metadata tham chiếu bị hỏng. File staging còn lại sau crash có thể được dọn. Artifact còn tham chiếu được giữ; thiếu/hỏng thì pipeline tạo lại. Membership và các quyết định loại trừ không bị xóa bởi thao tác clear theo model. Sau clear, cập nhật thư viện để tạo lại phần thiếu.

## Quy mô và giới hạn

- Discovery duyệt tuần tự, lưu vào SQLite; xử lý một ảnh tại một thời điểm, tái sử dụng model session. Không giữ ảnh giải mã hoặc toàn bộ vector của thư viện lớn trong RAM, không tạo ma trận N×N khi indexing.
- Danh sách ảnh và lịch sử được phân trang. Bộ đếm tiến độ có chi phí cố định; không nạp mô hình để đọc lịch sử.
- Giữ giới hạn **500 ảnh / 2.000 mặt** ở các màn tìm/nhóm hiện có. Thư viện lớn vẫn lập chỉ mục và xem danh sách được; việc tìm/nhóm toàn bộ 100k ảnh là công việc khác.
- Snapshot phục vụ thao tác nhóm vẫn được tạo trong RAM từ membership/cache. Không lưu nguyên ma trận so sánh, ảnh query hoặc trạng thái gallery của phiên.
- Hiện một thư viện có một root, có tùy chọn đệ quy; có thể đổi root qua UI. Không hợp nhất nhiều root trong cùng một membership.
- Chưa có quota/eviction tự động hoặc chính sách tự xóa lịch sử. Benchmark ảnh trùng tổng hợp không chứng minh hiệu năng/độ chính xác trên 100k ảnh thực khác nhau.

## CLI và kiểm thử

```powershell
cargo run --release --bin library_cli -- index data "D:\images" --strict
cargo run --release --bin library_cli -- history data
cargo run --release --bin library_cli -- files data 1
cargo run --release --bin library_cli -- pause data 1
cargo run --release --bin library_cli -- resume data 1
cargo run --release --bin library_cli -- retry data 1
cargo run --release --bin library_cli -- clear data sface --confirm
cargo run --release --bin library_cli -- cleanup data --confirm
```

CLI mặc định phân tích cả ảnh và mặt; `--visual` hoặc `--faces` giới hạn mô hình. Tham số tiếp theo của `files` là cursor đường dẫn cuối trang. Dùng thư mục cache riêng cho thử nghiệm; không chạy CLI sửa cache cùng lúc với desktop trên cùng database.

```powershell
cargo build --release --example benchmark_library
./examples/benchmark-library.ps1 -Fixture "D:\test-copies" -Count 100 -Report output/library-benchmark.json
```

Benchmark sao chép tối đa ba ảnh hợp lệ vào thư mục tạm, thêm ảnh trống trùng nội dung và một file hỏng. Nó kiểm tra cold/warm sau khi tạo lại engine, bộ đếm inference và phân trang. Wrapper PowerShell đo peak working set quan sát được. Không chỉnh ảnh nguồn.

Desktop hỗ trợ `IMAGE_INTELLIGENCE_DATA_DIR` là đường dẫn tuyệt đối để tách dữ liệu thử nghiệm (`data/` và `local/`). Không đặt biến này thì dùng thư mục dữ liệu Tauri như trước. Native smoke test `desktop/scripts/smoke-library.mjs` chỉ được gắn vào app đã chạy với root riêng; đọc đầu script để biết biến môi trường cần cung cấp.

Smoke `--warm` kiểm tra cache sau khi khởi động lại tiến trình; thêm `--maintenance` để thực sự clear từng model và kiểm tra chỉ model đó chạy lại. Chỉ dùng cờ này trên database thử nghiệm riêng. Các thao tác clear trong UI bình thường vẫn yêu cầu xác nhận.

Kết quả theo đợt được giữ ở [Cache handoff](../archive/CACHE_HANDOFF.md). Phần đã có/chưa nghiệm thu hiện hành ở [implementation status](../development/IMPLEMENTATION_STATUS.md).
