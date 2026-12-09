# CLI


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

### 5.1. Chuẩn bị ảnh kiểm thử

Sử dụng hai ảnh cục bộ bất kỳ. Thay các đường dẫn ví dụ bằng đường dẫn tệp thực tế trên máy tính:

```bash
IMG1="/c/path/to/image1.jpg"
IMG2="/c/path/to/image2.jpg"
ls -lh "$IMG1" "$IMG2"
```

Giữ dấu ngoặc kép quanh đường dẫn, đặc biệt khi tên tệp chứa dấu cách hoặc dấu ngoặc đơn.

### 5.2. Trích xuất embedding

```bash
cargo run --release --bin dinov2-engine -- "$IMG1"
```

Kết quả dự kiến bao gồm thời gian tải mô hình, thời gian suy luận, số chiều embedding (`384`) và 10 giá trị đầu tiên của embedding.

### 5.3. So sánh hai ảnh

```bash
cargo run --release --bin dinov2-engine -- "$IMG1" "$IMG2"
```

Sau khi build, cũng có thể chạy trực tiếp tệp thực thi:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Chạy CLI từ thư mục gốc của repository vì phiên bản hiện tại sử dụng đường dẫn tương đối đến mô hình. Về lý thuyết, độ tương đồng cosine nằm trong khoảng từ -1 đến 1; giá trị càng cao thì các embedding càng cùng hướng, không phải xác suất hay tỷ lệ phần trăm nội dung trùng khớp.

### 5.4. Quét thư mục bằng CLI

```bash
IMG_DIR="/c/path/to/images"
cargo run --release --bin scan -- "$IMG_DIR" 0.80
```

CLI quét thư mục hiện tại tìm đệ quy các tệp ảnh được hỗ trợ, trích xuất đặc trưng, so sánh embedding và gom nhóm các ảnh tương đồng. Các báo cáo được tạo gồm:

```text
output/groups.csv
output/similarity.csv
```

CLI quét ảnh là một điểm khởi chạy riêng; không nên mặc định rằng nó sử dụng bộ nhớ đệm SQLite hoặc snapshot trong RAM của giao diện Desktop, trừ khi mã nguồn đã được tái cấu trúc để dùng chung các thành phần này.

### 5.5. Phát hiện khuôn mặt bằng YuNet (CLI phát triển)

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

Xem [luồng dự án](../architecture/PROJECT_FLOW.md#81-phát-hiện-khuôn-mặt-bằng-yunet--cli) để biết chi tiết.
