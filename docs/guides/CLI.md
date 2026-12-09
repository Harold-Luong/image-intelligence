# CLI

Các block dưới dùng **Git Bash**, chạy từ root repository; thay các đường dẫn mẫu bằng file có thật. [Setup/model](../../README.md). Cú pháp được đối chiếu [main.rs](../../src/main.rs), [scan.rs](../../src/bin/scan.rs), [face_cli.rs](../../src/bin/face_cli.rs) và [library_cli.rs](../../src/bin/library_cli.rs).
Từ thư mục gốc của repository:

```bash
cargo check --lib
cargo build --release --bin dinov2-engine
```

Cargo tự động tải và build các dependency. Lần build đầu tiên cần kết nối Internet, trừ khi tất cả dependency và tệp nhị phân runtime dành cho nền tảng đã có trong bộ nhớ đệm.

Kiểm tra tệp thực thi:

```bash
ls -lh target/release/dinov2-engine.exe
```

## Chuẩn bị ảnh kiểm thử

Sử dụng hai ảnh cục bộ bất kỳ. Thay các đường dẫn ví dụ bằng đường dẫn tệp thực tế trên máy tính:

```bash
IMG1="/c/path/to/image1.jpg"
IMG2="/c/path/to/image2.jpg"
ls -lh "$IMG1" "$IMG2"
```

Giữ dấu ngoặc kép quanh đường dẫn, đặc biệt khi tên tệp chứa dấu cách hoặc dấu ngoặc đơn.

## Trích xuất embedding

```bash
cargo run --release --bin dinov2-engine -- "$IMG1"
```

Kết quả dự kiến bao gồm thời gian tải mô hình, thời gian suy luận, số chiều embedding (`384`) và 10 giá trị đầu tiên của embedding.

## So sánh hai ảnh

```bash
cargo run --release --bin dinov2-engine -- "$IMG1" "$IMG2"
```

Sau khi build, cũng có thể chạy trực tiếp tệp thực thi:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Chạy CLI từ thư mục gốc của repository vì phiên bản hiện tại sử dụng đường dẫn tương đối đến mô hình. Về lý thuyết, độ tương đồng cosine nằm trong khoảng từ -1 đến 1; giá trị càng cao thì các embedding càng cùng hướng, không phải xác suất hay tỷ lệ phần trăm nội dung trùng khớp.

## Quét thư mục bằng CLI

```bash
IMG_DIR="/c/path/to/images"
cargo run --release --bin scan -- "$IMG_DIR" 0.80
```

CLI quét thư mục hiện tại tìm đệ quy các tệp ảnh được hỗ trợ, trích xuất đặc trưng, so sánh embedding và gom nhóm các ảnh tương đồng. Các báo cáo được tạo gồm:

```text
output/groups.csv
output/similarity.csv
```

CLI `scan` có luồng riêng, không dùng SQLite cache/snapshot Desktop và không áp guard 500 ảnh của Desktop. Nó nạp vector và tạo ma trận cặp trong RAM nên không dùng làm công cụ indexing library lớn. Định dạng discovery là JPG/JPEG, PNG, WebP, BMP; không có TIFF trong danh sách của CLI này.

## Phát hiện khuôn mặt bằng YuNet (CLI phát triển)

Chạy từ thư mục gốc repository, với mô hình tại `models/face_detection_yunet_2026may.onnx`. Đây là đường dẫn cố định hiện tại trong `src/face_engine/yunet.rs`; CLI chưa có tham số đổi đường dẫn mô hình. Các lệnh này dùng YuNet độc lập với DINOv2.

```bash
cargo run --release --bin face_cli -- inspect
cargo run --release --bin face_cli -- detect "path/to/image.jpg" 0.7 640 "faces-single.png"
cargo run --release --bin face_cli -- detect-multiscale "path/to/image.jpg" 0.5 1280 "faces-multiscale.png"
```

Cú pháp: `face_cli detect|detect-multiscale <image> [threshold] [max_side] [output]`. Các tham số theo vị trí; muốn đặt tham số phía sau phải truyền đủ tham số phía trước.

| Lệnh | Ngưỡng mặc định | Cạnh dài tối đa mặc định | Hành vi |
| --- | ---: | ---: | --- |
| `inspect` | — | — | Chạy tensor toàn số 0 `[1, 3, 320, 320]`, in kích thước/số phần tử đầu ra; không phát hiện trên ảnh thật |
| `detect` | 0.7 | 640 | Phát hiện tại một kích thước ảnh đã resize |
| `detect-multiscale` | 0.5 | 1280 | Chạy các mức 320/640/1280 không vượt `max_side`, thêm `max_side`, rồi gộp và loại khung trùng |

`threshold` phải hữu hạn trong `[0, 1]`; `max_side` trong `[32, 4096]`. Không phóng to ảnh nhỏ; chế độ nhiều kích thước bỏ các mức có cùng kích thước hiệu dụng. Hai lệnh phát hiện mặc định lưu `face-detected.png`, từ chối nếu đường dẫn đầu ra đã tồn tại. Thư mục chứa ảnh đầu ra phải có sẵn.

CLI in thời gian, số khuôn mặt, confidence, bounding box `[x, y, width, height]` và 5 điểm mốc theo pixel ảnh gốc. Ảnh kết quả có khung xanh lá và điểm mốc đỏ; vẫn lưu ảnh khi không tìm thấy khuôn mặt. Confidence là điểm phát hiện, không phải độ giống danh tính; `Face #1` chỉ là số thứ tự trong lượt chạy.

CLI còn có `align <image> [output_directory]`, `embed <image>` và `compare <image1> <image2> [threshold]`; hai lệnh sau yêu cầu mỗi ảnh có đúng một mặt và cần `models/face_recognition_sface_2021dec.onnx`. Desktop hỗ trợ nhiều mặt, so sánh và [nhóm cả thư mục](../features/FACE_FOLDER_GROUPING.md). Cache khuôn mặt SQLite được dùng trên desktop và lệnh mới `scan-faces <folder> [cache_directory] [--strict]`; xem thống kê bằng `cache-status [cache_directory]`. Chưa có kho danh tính. Multi-scale YuNet thay đổi kích thước đầu vào; multi-scale DINOv2 so sánh các vùng ảnh.

`align` dùng detection mặc định 0.65, xuất crop theo output directory; `embed` và `compare` dùng SFace, `compare` mặc định cosine threshold 0.363. Không có CLI `embed-all` hoặc `compare-all`. Xem [AI models](../architecture/AI_MODELS.md) về input/output và các default khác nhau giữa CLI/Desktop.

## CLI quản lý library

`library_cli <command> <cache-directory> [argument]` dùng schema/cache chung với Desktop, nhưng vị trí file do tham số quyết định. Không chạy thao tác ghi đồng thời với Desktop trên cùng database.

| Command | Đối số sau cache directory |
| --- | --- |
| `index` | `<folder> [--strict] [--visual hoặc --faces]`; mặc định `all`, đệ quy |
| `status` | Không có; library đang active |
| `history` | Không có; 20 lượt gần nhất |
| `files` | `<scan-id> [last-path-cursor]`; 100 mục/trang |
| `pause`, `cancel`, `resume`, `retry` | `<scan-id>` |
| `clear` | `<dinov2 hoặc yunet hoặc sface> --confirm` |
| `cleanup` | `--confirm`; artifact mồ côi trong cache root |

Ví dụ và semantics resume/retry/clear ở [Library](../storage/LIBRARY.md). Thay scan ID `1` trong ví dụ bằng ID từ lịch sử. `library_cli` xác định models từ root crate lúc build; các CLI ảnh/mặt trực tiếp dùng path tương đối từ working directory.
