# Image Intelligence

Nền tảng phân tích và tổ chức hình ảnh bằng AI chạy cục bộ, hỗ trợ tìm kiếm ảnh tương đồng về mặt thị giác, phát hiện các ảnh có khả năng trùng lặp, phân cụm và sắp xếp hình ảnh. Dự án được xây dựng bằng Rust, ONNX Runtime, Tauri và Vue.

Phiên bản hiện tại sử dụng DINOv2-Small để trích xuất vector đặc trưng (embedding) và gom nhóm các hình ảnh tương đồng ngay trên máy tính. Quá trình phân tích ảnh không cần đến dịch vụ AI trên đám mây.

Đã tích hợp YuNet + SFace trên CLI và desktop: phát hiện, căn chỉnh, so sánh khuôn mặt và nhóm ảnh theo khuôn mặt tương đồng trong thư mục. Chưa tự gán tên hoặc xác nhận danh tính người/nhân vật.

Thư viện dùng chung đã lưu membership và lịch sử quét trong SQLite, xử lý tăng dần DINOv2/YuNet/SFace, hỗ trợ tạm dừng/tiếp tục/thử lại, phân trang ảnh và quản lý cache theo model. Xem [hướng dẫn thư viện](docs/UNIFIED_LIBRARY.vi.md), [hướng dẫn cache](docs/FACE_CACHE.vi.md) và [kiểm chứng/việc còn lại](docs/CACHE_HANDOFF.vi.md). Giới hạn tìm/nhóm hiện tại vẫn là 500 ảnh / 2.000 mặt; lập chỉ mục thư viện lớn hơn không bỏ các giới hạn này.

## Tính năng

- Suy luận bằng DINOv2-Small ONNX, tạo vector embedding 384 chiều đã được chuẩn hóa.
- Trích xuất embedding từ một ảnh và tính độ tương đồng cosine giữa hai ảnh.
- Quét đệ quy thư mục và tự động phân cụm ảnh tương đồng về mặt thị giác.
- Giao diện desktop hỗ trợ xem trước ảnh, thư viện ảnh theo nhóm và tiến độ quét.
- Độ tương đồng với ảnh tham chiếu, độ tương đồng trung bình/tối thiểu của nhóm và ma trận tương đồng giữa các cặp ảnh.
- Bộ nhớ đệm embedding SQLite lưu lâu dài, sử dụng khóa dựa trên nội dung ảnh, checksum của mô hình và phiên bản đặc trưng.
- Băm nội dung bằng SHA-256 và chỉ khởi tạo mô hình khi cần thiết.
- Phân cụm lại từ embedding trong RAM mà không cần chạy lại mạng nơ-ron.
- Tìm kiếm ảnh từ ảnh mẫu trong bộ sưu tập (Image Retrieval), xếp hạng chính xác theo cosine, hỗ trợ ngưỡng/Top-K và chỉ báo trùng lặp SHA-256.
- Tùy chọn tìm kiếm đa vùng (Multi-scale Retrieval) với các vùng Global/Full/Upper/Lower, bộ nhớ đệm độc lập cho từng vùng, thông tin chẩn đoán so sánh chéo vùng và cách tính điểm có thể cấu hình.
- Phát hiện ảnh trùng lặp bằng SHA-256 kết hợp so khớp toàn ảnh giữa các phiên bản khác nhau về kích thước, định dạng và mức nén; đề xuất ảnh nên giữ dựa trên chất lượng và dọn dẹp qua Thùng rác Windows sau khi xác nhận.
- CLI độc lập và xuất kết quả quét thư mục ra CSV.
- CLI YuNet hỗ trợ kiểm tra mô hình, phát hiện khuôn mặt ở một hoặc nhiều kích thước và lưu ảnh đánh dấu.
- Desktop **Khuôn mặt → Nhóm theo thư mục**: quét thư mục con, nhóm mặt bằng SFace, xem ảnh nguồn, loại/khôi phục và đổi ngưỡng để nhóm lại không chạy AI. Xem [hướng dẫn và giới hạn](docs/FACE_FOLDER_GROUPING.vi.md).
- Desktop **Khuôn mặt → Tìm nhân vật**: chọn ảnh mẫu, chọn một/vài mặt hoặc để trống để dùng tất cả; tìm các ảnh thư viện chứa ít nhất một mặt phù hợp, xếp theo điểm giống nhau. Có thể đổi mức giống nhau và tìm lại từ thư viện đã quét. Xem [hướng dẫn](docs/FACE_SEARCH.vi.md).

Tìm kiếm vector HNSW và kho danh tính có nhãn chưa được triển khai. Chỉ dựa vào độ tương đồng DINOv2 không thể khẳng định hai tệp giống hệt nhau hoặc hai ảnh chứa cùng một nhân vật; hãy sử dụng màn hình phát hiện ảnh trùng lặp riêng để dọn dẹp.

## 1. Công nghệ sử dụng

| Thành phần | Công nghệ |
| --- | --- |
| Bộ xử lý lõi | Rust (edition 2024) |
| Suy luận mô hình | ONNX Runtime thông qua `ort` 2.0.0-rc.10 |
| Mô hình AI | DINOv2-Small (tìm ảnh tương đồng), YuNet (phát hiện mặt), SFace (đặc trưng khuôn mặt) |
| Tiền xử lý ảnh | Crate `image` của Rust |
| Bộ nhớ đệm lưu lâu dài | SQLite thông qua `rusqlite` |
| Băm nội dung | SHA-256 |
| Framework desktop | Tauri 2 |
| Frontend | Vue 3, TypeScript, Vite |
| Trình quản lý gói | Cargo, npm |

## 2. Yêu cầu môi trường (Windows)

Quy trình phát triển hiện tại hướng đến Windows 11 x64, sử dụng Git Bash và bộ công cụ Rust MSVC. Các nền tảng khác chưa được kiểm chứng.

Cài đặt các công cụ sau trước khi clone repository:

| Yêu cầu | Đường dẫn cài đặt |
| --- | --- |
| Git for Windows (bao gồm Git Bash) | https://git-scm.com/download/win |
| Visual Studio C++ Build Tools | https://visualstudio.microsoft.com/visual-cpp-build-tools/ |
| Microsoft Edge WebView2 Runtime | https://developer.microsoft.com/microsoft-edge/webview2/ |
| Rust stable (toolchain MSVC, hỗ trợ edition 2024) | https://rustup.rs/ |
| Node.js LTS và npm | https://nodejs.org/en/download |

Khi cài Visual Studio Build Tools, chọn **Desktop development with C++**, bao gồm công cụ biên dịch MSVC x64/x86 và Windows SDK. WebView2 thường đã có sẵn trên Windows 11; hãy cài đặt nếu còn thiếu. Tham khảo [yêu cầu môi trường chính thức của Tauri 2](https://v2.tauri.app/start/prerequisites/).

Node.js 24 LTS là phiên bản cơ sở được đề xuất cho quá trình phát triển, tùy thuộc vào yêu cầu trong `package.json` của dự án. Với cấu hình hiện tại, không cần cài Tauri CLI toàn cục, Python, PyTorch, Transformers hoặc SQLite riêng. Cargo có thể tải các tệp nhị phân ONNX Runtime dành cho nền tảng trong lần build đầu tiên nếu các tính năng tải xuống mặc định được bật.

Sau khi cài đặt, mở cửa sổ Git Bash mới và kiểm tra:

```bash
git --version
rustc --version
cargo --version
rustup show active-toolchain
node --version
npm --version
```

Đối với Windows x64, Rust toolchain cần sử dụng target `x86_64-pc-windows-msvc`. Nếu cần, chạy:

```bash
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup default stable-x86_64-pc-windows-msvc
```

## 3. Clone repository

Chọn bất kỳ thư mục nào để lưu mã nguồn trên máy tính:

```bash
git clone https://github.com/Harold-Luong/image-intelligence.git
cd image-intelligence
```

Nếu repository ở chế độ riêng tư, hãy xác thực bằng tài khoản GitHub có quyền truy cập. Thư mục cục bộ không nhất thiết phải có tên `dinov2-engine`; crate Rust hiện vẫn giữ tên này.

Tất cả câu lệnh bên dưới sử dụng Git Bash. Trừ khi có chỉ dẫn khác, hãy chạy từ thư mục gốc của repository.

## 4. Tải mô hình DINOv2 ONNX

Không đưa mô hình vào Git. Hãy tải riêng sau khi clone repository.

- Mô hình gốc: [facebook/dinov2-small](https://huggingface.co/facebook/dinov2-small)
- Bản chuyển đổi ONNX: [onnx-community/dinov2-small-ONNX](https://huggingface.co/onnx-community/dinov2-small-ONNX)
- Biến thể mô hình: bản đầy đủ `onnx/model.onnx` (khoảng 88.5 MB)
- Đường dẫn cục bộ dự kiến: `models/dinov2-small.onnx`

URL sau cố định mô hình ở một revision cụ thể trên Hugging Face để đảm bảo khả năng tái lập:

```bash
mkdir -p models
curl -fL --retry 3 -o models/dinov2-small.onnx \
  https://huggingface.co/onnx-community/dinov2-small-ONNX/resolve/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx
```

Kiểm tra tệp đã tải:

```bash
ls -lh models/dinov2-small.onnx
printf '%s\n' '6266c3cd72db6953cecdcbfeab9422a9f783d96f1a4e296ba70ffbac43b54a18  models/dinov2-small.onnx' | sha256sum -c -
```

Kết quả kiểm tra checksum dự kiến:

```text
models/dinov2-small.onnx: OK
```

Nếu kiểm tra checksum thất bại, hãy tải lại mô hình. Không thay thế bằng mô hình lượng tử hóa (quantized) hoặc mô hình được xuất theo cách khác khi chưa kiểm tra khả năng tương thích với engine Rust. Tham khảo [tệp mô hình và checksum đã công bố](https://huggingface.co/onnx-community/dinov2-small-ONNX/blob/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx).

## 5. Build và kiểm thử engine Rust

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

CLI còn có `align <image> [output_directory]`, `embed <image>` và `compare <image1> <image2> [threshold]`; hai lệnh sau yêu cầu mỗi ảnh có đúng một mặt và cần `models/face_recognition_sface_2021dec.onnx`. Desktop hỗ trợ nhiều mặt, so sánh và [nhóm cả thư mục](docs/FACE_FOLDER_GROUPING.vi.md). Cache khuôn mặt SQLite được dùng trên desktop và lệnh mới `scan-faces <folder> [cache_directory] [--strict]`; xem thống kê bằng `cache-status [cache_directory]`. Chưa có kho danh tính. Multi-scale YuNet thay đổi kích thước đầu vào; multi-scale DINOv2 so sánh các vùng ảnh.

Xem [luồng dự án](docs/PROJECT_FLOW.vi.md#81-phát-hiện-khuôn-mặt-bằng-yunet--cli) để biết chi tiết.

## 6. Chạy ứng dụng Desktop

Từ thư mục gốc của repository:

```bash
cd desktop
npm ci
```

`npm ci` cài đặt các phiên bản được ghi trong `package-lock.json`. Nếu không có lockfile, sử dụng `npm install` thay thế.

Kiểm tra frontend và Tauri CLI cục bộ:

```bash
npm run tauri -- --version
npm run build
```

Kiểm tra backend Rust:

```bash
cd src-tauri
cargo check
cd ..
```

Khởi chạy ứng dụng Desktop ở chế độ phát triển:

```bash
npm run tauri dev
```

Để tối ưu hiệu năng suy luận và phân cụm trong quá trình phát triển:

```bash
npm run tauri dev -- --release
```

Plugin Tauri Dialog và cấu hình asset protocol hiện có sẵn trong mã nguồn. Không cần thêm lại plugin hoặc thay đổi quyền của nó sau khi clone mới, trừ khi gặp vấn đề cấu hình thực tế.

### 6.1. So sánh ảnh (Compare Images)

1. Mở ứng dụng Desktop.
2. Chọn ảnh A và ảnh B.
3. Nhấn **Compare Images** (So sánh ảnh).
4. Xem hai ảnh, điểm tương đồng cosine và thời gian thực thi.

### 6.2. Quét thư mục (Folder Scanner)

1. Nhấn **Browse** và chọn thư mục ảnh trên máy tính.
2. Thiết lập ngưỡng tương đồng (bắt đầu với `0.80`).
3. Nhấn **Start Scan**.
4. Theo dõi tiến độ quét, các nhóm ảnh, thống kê nhóm và cảnh báo.
5. Mở rộng **View Similarity Matrix** để xem điểm tương đồng giữa các cặp ảnh trong nhóm có kích thước được hỗ trợ.
6. Có thể ẩn các nhóm chỉ chứa một ảnh.

Để kiểm thử ban đầu, sử dụng thư mục chứa khoảng 20–100 ảnh. Bộ quét Desktop hiện giới hạn ở 500 ảnh được phát hiện.

### 6.3. Bộ nhớ đệm embedding và phân cụm lại

Lần quét đầu tiên lưu các embedding được trích xuất thành công vào cơ sở dữ liệu SQLite cục bộ. Các lần quét sau có thể tái sử dụng embedding khi nội dung ảnh và phiên bản mô hình/đặc trưng trùng khớp.

| Trường hoặc thao tác trên UI | Ý nghĩa |
| --- | --- |
| Cache Hits | Các ảnh có embedding được tái sử dụng trong lần quét gần nhất |
| New Embeddings | Các ảnh có embedding mới được trích xuất và lưu trong lần quét gần nhất |
| Start Scan | Tìm tệp, kiểm tra cache, suy luận embedding còn thiếu và phân cụm |
| Apply Threshold | Phân cụm lại embedding trong RAM từ lần quét thành công gần nhất mà không suy luận mới |

Cách kiểm thử:

1. Quét thư mục lần đầu tiên.
2. Quét lại thư mục mà không thay đổi tệp. Kết quả dự kiến là không có embedding mới và tất cả ảnh hợp lệ đã xử lý đều được lấy từ cache, với điều kiện mô hình và phiên bản đặc trưng không thay đổi.
3. Thay đổi ngưỡng và nhấn **Apply Threshold**. Thao tác này không đọc lại tệp ảnh hoặc chạy mô hình.
4. Khởi động lại ứng dụng và quét lại để xác minh khả năng lưu lâu dài của cache.

Thống kê cache hiển thị sau khi phân cụm lại phản ánh lần quét gần nhất, không phải số lần suy luận của thao tác phân cụm lại. Nếu tệp được thêm, xóa hoặc thay đổi, hãy dùng **Start Scan** thay vì **Apply Threshold**.

### 6.4. Ảnh trùng lặp, lựa chọn chất lượng và dọn dẹp

1. Mở **Ảnh trùng lặp**, chọn thư mục rồi nhấn **Tìm ảnh trùng**.
2. Kiểm tra các nhóm **Trùng file (SHA-256)** và **Cùng ảnh · Khác phiên bản**. Nhóm thứ hai tìm các phiên bản của cùng một ảnh toàn phần nhưng khác độ phân giải, cách mã hóa hoặc mức nén. Tính năng quét cả thư mục con, hỗ trợ tối đa 500 tệp ảnh và không tải hay chạy mô hình AI.
3. Bản sao được đề xuất sẽ tự động được chọn. Thẻ ảnh hiển thị kích thước, định dạng và độ sắc nét tương đối. Việc đề xuất ưu tiên độ sắc nét đo được ở cùng một tỷ lệ; giữa các bản có độ sắc nét chênh không quá 10% so với bản sắc nét nhất, hệ thống ưu tiên số pixel, sau đó đến mức lượng tử hóa JPEG mịn hơn, rồi độ sắc nét và đường dẫn để phân định khi bằng nhau. Dung lượng tệp không phải điểm chất lượng. Có thể xem trước ảnh và chọn một bản khác để **Giữ lại**.
4. Nhấn **Dọn N bản trùng**. Hộp thoại xác nhận liệt kê tệp được giữ lại và tất cả tệp sẽ được di chuyển.
5. Xác nhận **Chuyển N tệp vào Thùng rác**, hoặc chọn **Hủy** để giữ nguyên các tệp.

Quá trình dọn dẹp kiểm tra lại từng tệp theo SHA-256 riêng đã ghi nhận khi quét, kể cả phiên bản được giữ lại: các biến thể hình ảnh không nhất thiết có cùng hash. Tất cả ứng viên được kiểm tra trước khi bắt đầu di chuyển bất kỳ tệp nào, sau đó từng tệp được kiểm tra lại ngay trước khi di chuyển. Tệp bị thay đổi hoặc không còn tồn tại sẽ gây lỗi; các liên kết và junction bị loại trừ. Thao tác luôn giữ lại một bản đã được xác minh và sử dụng Thùng rác Windows, không có cơ chế dự phòng xóa vĩnh viễn. Có thể khôi phục tệp đã di chuyển từ Thùng rác Windows khi cần. Chuyển tệp vào Thùng rác không giải phóng dung lượng ổ đĩa ngay lập tức. Dung lượng ảnh trùng được hiển thị là tổng dung lượng thực tế của các tệp được chọn để loại bỏ và được cập nhật khi thay đổi bản cần giữ.

Kết quả được cập nhật sau mỗi lần dọn dẹp nhóm, kể cả khi có lỗi một phần. Mỗi lần thực hiện dọn dẹp sẽ xóa kết quả tương đồng/so sánh trước đó để tránh hiển thị tệp không còn tồn tại; hãy quét lại để làm mới kết quả. Cache embedding SQLite lưu lâu dài vẫn được giữ nguyên. Kết quả quét ảnh trùng lặp chỉ nằm trong RAM và cần quét lại sau khi khởi động lại ứng dụng.

**So khớp hình ảnh.** Giải mã mỗi nội dung tệp khác biệt đúng một lần, áp dụng hướng xoay EXIF và so sánh mẫu toàn ảnh 128×128, giữ nguyên kênh alpha. Các ứng viên phải có tỷ lệ khung hình chênh lệch không quá 1%, khoảng cách difference-hash 64 bit không quá 10, sai số tuyệt đối trung bình RGBA đã chuẩn hóa không quá 0.025 và độ tương đồng cấu trúc cục bộ trung bình (SSIM) ít nhất 0.97. Mỗi ô 8×8 phải vượt qua kiểm tra sai số màu/alpha và đạt SSIM ≥ 0.65; tối đa 12 trong số 256 ô được phép có SSIM dưới 0.90. Mọi phiên bản khác biệt phải khớp với tất cả phiên bản khác trong cùng nhóm, vì vậy chỉ riêng việc A khớp B và B khớp C không bao giờ đủ để gộp A và C. Các nhóm có hash giống hệt nhau được giữ cùng nhau. Việc so khớp mang tính xác định và thận trọng; đây là các ngưỡng heuristic ban đầu, không phải xác suất hoặc bằng chứng rằng các pixel giống hệt nhau.

**Chất lượng và giới hạn.** Độ sắc nét tương đối được tính bằng năng lượng Laplacian sau khi đổi kích thước về 512×512 và làm mịn nhẹ để giảm ảnh hưởng của nhiễu do nén. Bảng lượng tử hóa JPEG được dùng làm tiêu chí phân định mức nén khi độ sắc nét tương đương và độ phân giải bằng nhau; định dạng không phải JPEG không bị trừ điểm lượng tử hóa JPEG. Cách này không thể khôi phục lịch sử chỉnh sửa ảnh gốc: JPEG được lưu thành PNG, phóng to nhân tạo, tăng sắc nét, nhiễu và các lần nén trước đó có thể làm sai lệch đề xuất. Tệp lớn nhất hoặc PNG không được đảm bảo là bản gốc tốt nhất. Các ảnh so khớp về mặt thị giác cần được xem xét trong hộp thoại xác nhận hiện có; những chỉnh sửa nhỏ có thể không được phát hiện và ảnh nén mạnh có thể bị bỏ sót khi tìm ảnh trùng. Ảnh bị cắt, thay đổi chủ thể, chỉnh sửa watermark và ảnh chỉ tương đồng về ngữ nghĩa không phải đối tượng so khớp của tính năng này. Hồ sơ màu (color profile) không được chuẩn hóa. PNG/WebP động, TIFF (có thể nhiều trang), tệp không giải mã được, tệp lớn hơn 128 MB và ảnh lớn hơn 40 megapixel chỉ được so khớp theo hash chính xác, kèm cảnh báo rõ ràng; bộ nhớ cấp phát cho bộ giải mã giới hạn ở 256 MiB. Không có mô hình AI, dependency hoặc cache lưu lâu dài mới. Các nhóm tương đồng AI không bao giờ bị tự động xóa.

**Kiểm chứng.** `cargo test --lib duplicates` bao phủ các biến thể PNG/BMP/WebP/JPEG được tạo để kiểm thử, thay đổi kích thước, ưu tiên chất lượng JPEG, bản sao lớn hơn nhưng mờ hơn, thay đổi chủ thể/màu/alpha/cắt ảnh, hướng xoay EXIF, gom nhóm không bắc cầu, chế độ dự phòng chỉ so khớp hash chính xác và kiểm tra lại/lỗi một phần trong khi dọn dẹp. Các dữ liệu kiểm thử này phục vụ kiểm thử hồi quy, không phải benchmark độ chính xác trên bộ ảnh đã gán nhãn. `desktop/scripts/smoke-duplicates.mjs` kiểm thử UI thông qua cầu nối Tauri giả lập, sử dụng cùng môi trường Playwright/Edge bên ngoài như script smoke test của tính năng tìm kiếm ảnh.

### 6.5. Image Retrieval — Tìm ảnh tương đồng

1. Mở **Tìm ảnh tương đồng**. Chọn **Chọn thư mục và lập chỉ mục**, hoặc sử dụng lại bộ sưu tập từ một lần **Quét thư mục** đã hoàn tất. Quá trình lập chỉ mục bao gồm thư mục con và vẫn áp dụng giới hạn an toàn 500 ảnh.
2. Chọn **Chọn ảnh mẫu**. Ảnh tham chiếu có thể nằm ngoài bộ sưu tập. Ảnh xem trước, đường dẫn, tên tệp và độ phân giải (nếu có) được hiển thị trong bảng truy vấn.
3. Chọn chế độ tìm kiếm: chỉ theo ngưỡng, chỉ theo Top-K hoặc kết hợp cả hai. Thiết lập ban đầu là cosine **0.70** và tối đa **100** kết quả. Top-K hỗ trợ 10/20/50/100/500 và giới hạn tùy chỉnh là số nguyên từ 1–500; ngưỡng hỗ trợ toàn bộ khoảng cosine từ −1 đến 1.
4. Có thể loại trừ đường dẫn ảnh mẫu (mặc định bật) và/hoặc tất cả tệp có cùng SHA-256 (mặc định tắt). Nhấn **Tìm ảnh**.
5. Xem các thẻ ảnh đã xếp hạng, điểm số, nhãn trùng lặp và cảnh báo. Nhấn ảnh thu nhỏ để xem kích thước lớn hơn hoặc chọn **Dùng làm ảnh mẫu** để tìm kiếm từ kết quả đó.

Mỗi ứng viên được so sánh độc lập với ảnh mẫu. Ví dụ, nếu B–A = 0.90, B–C = 0.85 và A–C = 0.60, tìm kiếm bằng ảnh B với ngưỡng 0.80 sẽ trả về cả A và C. Quy tắc phân cụm nghiêm ngặt yêu cầu tất cả thành viên phải đạt ngưỡng tương đồng với nhau không áp dụng cho tính năng tìm kiếm ảnh.

Kết quả được sắp xếp theo cosine giảm dần, sau đó theo đường dẫn đầy đủ nếu điểm bằng nhau. **Đạt điều kiện** đếm số ảnh khớp trước khi áp dụng Top-K; **Kết quả hiển thị** đếm số thẻ kết quả được trả về. **Ảnh đã so sánh** không tính các tệp bị thiếu/thay đổi và các ảnh do người dùng chọn loại trừ. Việc thay đổi thiết lập đánh dấu kết quả hiện tại là đang chờ cập nhật cho đến lần tìm kiếm tiếp theo; không chạy lại suy luận cho các ứng viên. Ảnh thu nhỏ được tải khi cần (lazy loading).

| Điểm cosine | Nhãn UI tạm thời |
| --- | --- |
| ≥ 0.95 | Rất cao |
| ≥ 0.80 | Cao |
| ≥ 0.65 | Vừa |
| ≥ 0.50 | Thấp |
| < 0.50 | Yếu |

Các nhãn và giá trị mặc định này chưa được hiệu chỉnh cho bộ dữ liệu của bạn. Điểm số không phải xác suất, kết quả xác minh danh tính hay tỷ lệ phần trăm độ tin cậy. Giá trị hiển thị **1.0000** không khẳng định hai tệp giống hệt nhau; **Trùng SHA-256** dựa trên nội dung hiện tại của tệp.

**Cache và kiến trúc.** `folder_scan::index_folder` thực hiện tìm tệp và trích xuất embedding cho cả bộ quét thư mục và tính năng tìm kiếm. Quá trình lập chỉ mục phục vụ tìm kiếm bỏ qua bước phân cụm. `ScanSnapshot` lưu đường dẫn, vector đã chuẩn hóa, hash của ảnh, metadata tệp và khóa mô hình/đặc trưng trong RAM. Tính năng tìm kiếm mượn các vector này và không bao giờ tìm trên các bản ghi SQLite không liên quan. Chi phí tính điểm chính xác là O(N × 384); chi phí sắp xếp là O(M log M) với M ảnh đạt ngưỡng. Không sử dụng chỉ mục gần đúng hay mô hình bổ sung.

`image_retrieval::rank_candidates` là API xếp hạng thuần túy có thể tái sử dụng. `retrieve_similar_images` xử lý xác thực tệp và cache ảnh mẫu. Nếu SHA-256 của ảnh mẫu có trong cache, vector SQLite được tái sử dụng; nếu không, engine DINOv2 hiện có được chạy một lần và lưu kết quả. Schema cơ sở dữ liệu và khóa `dinov2-small-cls-preprocess-v1:<model checksum>` vẫn tương thích. Checksum mô hình vẫn được xác minh trong mỗi lần tìm kiếm, vì vậy tìm kiếm khi đã có cache vẫn bao gồm thao tác đọc đĩa/kiểm tra checksum, không chỉ so sánh vector; điều này chậm hơn đáng kể ở các bản build debug chưa được tối ưu.

Các command Tauri bất đồng bộ `index_image_collection` và `retrieve_similar_images` thực hiện công việc có tính chất blocking trong các worker, dưới cơ chế bảo vệ thao tác dùng chung hiện có. `indexed_collection` cung cấp metadata từ cùng `ScanState` mà Folder Scanner sử dụng. Việc thay thế chỉ mục làm mất hiệu lực kết quả nhóm cũ; một lần quét thư mục mới sẽ cập nhật bộ sưu tập của tính năng tìm kiếm. Dọn dẹp ảnh trùng lặp xóa các màn hình kết quả và snapshot không còn hợp lệ. Tính năng tìm kiếm chỉ đọc ảnh nguồn và ghi vào cache embedding hiện có.

**Giới hạn hiện tại.** Membership thư viện dùng chung đã lưu trong SQLite và được phục hồi cùng cache tương thích sau khi khởi động lại. Các ứng viên bị thiếu/thay đổi được bỏ qua kèm cảnh báo. Cập nhật thư viện sau khi thêm, chỉnh sửa, di chuyển hoặc đổi tên tệp; nội dung không thay đổi vẫn tái sử dụng vector. Kiểm tra tính cập nhật dựa trên metadata, có kiểm tra thêm hash khi xác định bản sao chính xác. Strict indexing tính lại SHA-256; fast mode có thể bỏ sót chỉnh sửa giữ nguyên size/mtime. Các chỉnh sửa tệp đồng thời từ bên ngoài không bị khóa. Byte của ảnh mẫu và checksum mô hình được kiểm tra lại khi tìm kiếm. Pipeline center crop/Global của DINOv2 có thể bỏ sót chi tiết nhỏ và phản ứng với bối cảnh, trang phục hoặc bố cục thay vì danh tính chủ thể. JPEG, PNG, WebP, BMP và TIFF được phát hiện theo bộ quét hiện có; lỗi giải mã/mô hình được báo cáo. Mô hình phải có sẵn; đóng gói production chưa được kiểm chứng. Xem [hướng dẫn thư viện](docs/UNIFIED_LIBRARY.vi.md) về giới hạn indexing và quản lý.

Xem [đánh giá tính năng tìm kiếm và kết quả đo thực tế](docs/RETRIEVAL_EVALUATION.md) để biết các kiểm thử có thể tái lập và những tình huống về độ chính xác còn cần đánh giá.

### 6.6. Multi-scale Embedding và Retrieval — Trích xuất đặc trưng và tìm kiếm đa vùng

Mở **Tìm ảnh tương đồng**, lập chỉ mục hoặc sử dụng lại bộ sưu tập, chọn một ảnh mẫu rồi chọn **Phương pháp tìm kiếm → Multi-scale**. Standard (Global) vẫn là mặc định và giữ nguyên cách tính điểm, khóa cache, các tùy chọn loại trừ và hành vi ngưỡng/Top-K ban đầu. Multi-scale tìm kiếm chính xác trên cùng bộ sưu tập, không lọc trước theo điểm Global và không sử dụng mô hình bổ sung.

| Vùng ảnh (View) | Pixel đầu vào cho DINOv2-Small |
| --- | --- |
| Global | Pipeline cũ không thay đổi: đổi kích thước cạnh ngắn nhất thành 256 bằng Catmull-Rom, sau đó cắt vùng trung tâm 224×224 với tọa độ nguyên. |
| Full Image | Đưa toàn bộ ảnh vào khung 224×224, giữ nguyên tỷ lệ khung hình, làm tròn kích thước về số nguyên và căn giữa với vùng đệm letterbox RGB `(124,116,104)`. |
| Upper Region | Toàn bộ chiều rộng, lấy `ceil(height × 0.65)` hàng pixel đầu tiên, sau đó áp dụng cùng pipeline letterbox. |
| Lower Region | Toàn bộ chiều rộng, lấy `ceil(height × 0.65)` hàng pixel cuối cùng, sau đó áp dụng cùng pipeline letterbox. |

Upper/Lower chồng lấn khoảng 30%; điều này không có nghĩa chủ thể hoặc khuôn mặt nằm trong các vùng đó. Mỗi vùng cao ít nhất một pixel. Tất cả các view sử dụng quy trình chuẩn hóa ImageNet RGB/CHW hiện có và tạo vector CLS 384 chiều đã được xác thực, có giá trị hữu hạn và chuẩn hóa L2. Tỷ lệ cắt, màu vùng đệm và trọng số mặc định đang ở giai đoạn thử nghiệm.

**Điều khiển và xem trước.** Có thể bật Full/Upper/Lower độc lập; Global vẫn luôn khả dụng. **Xem các vùng ảnh mẫu** hiển thị các pixel 224×224 thực tế trước khi chuẩn hóa do Rust tạo ra, kèm giới hạn vùng ảnh nguồn, kích thước sau khi resize, vùng cắt và vùng đệm. Ảnh gốc vẫn nằm trong bảng truy vấn. Thẻ kết quả hiển thị điểm cuối cùng, điểm Global và cặp view được phép so sánh có điểm cao nhất. **Xem chi tiết điểm và vùng** mở bảng điểm và các vùng ảnh đặt cạnh nhau. Ảnh xem trước được đọc từ tệp hiện tại; hãy lập chỉ mục lại nếu tệp đã thay đổi kể từ lần tìm kiếm.

| Chiến lược | Công thức chính xác / hành vi |
| --- | --- |
| Global Only | Cosine Global-to-Global ban đầu. Các view bổ sung đã bật vẫn khả dụng để chẩn đoán. |
| Weighted Average (mặc định Multi-scale) | Tổng cosine của các cặp cùng view theo trọng số Global/Full/Upper/Lower, ban đầu là `0.30 / 0.30 / 0.25 / 0.15`. Các trọng số hữu hạn, không âm được chuẩn hóa trên các điểm hợp lệ thuộc view đã bật; ít nhất một trọng số khả dụng phải lớn hơn 0. |
| Maximum Similarity | Cosine lớn nhất trong các cặp được phép. Tùy chọn thử nghiệm nhằm tăng độ bao phủ (recall): một bối cảnh hoặc vùng cục bộ giống nhau có thể chi phối điểm số. |
| Balanced Multi-scale | `0.50 × Global + 0.30 × mean(available Full/Full, Upper/Upper, Lower/Lower) + 0.20 × best permitted non-Global pair`. Bỏ các thành phần không khả dụng và chuẩn hóa lại trọng số của các thành phần còn lại. Trọng số view tùy chỉnh chỉ áp dụng cho Weighted Average. |

So sánh chéo vùng (Cross-view) cho phép **Full↔Upper** và **Full↔Lower**, theo cả hai chiều ảnh mẫu/ứng viên. Không so sánh Global với các vùng cục bộ, hoặc Upper với Lower. Cross-view ảnh hưởng đến xếp hạng Maximum và Balanced; Weighted và Global Only chỉ hiển thị điểm cross-view để chẩn đoán. Các ảnh có điểm cuối cùng bằng nhau được sắp xếp theo đường dẫn đầy đủ. Ngưỡng được áp dụng cho điểm cuối cùng, sau đó mới áp dụng Top-K. Điểm vẫn nằm trong `[-1,1]`; không phải xác suất cùng danh tính. View bị thiếu/không hợp lệ được báo cáo rõ ràng, không điền thay bằng 0 hoặc 1. Điểm không đầy đủ có cờ **degraded** (suy giảm) và không tương đương với điểm có đầy đủ các view.

**Chuẩn bị và cache.** Nhấn **Tìm ảnh** để tạo các view còn thiếu khi cần, hoặc **Chuẩn bị multi-scale cho bộ ảnh** để chuẩn bị các view đã bật cho bộ sưu tập hiện tại mà không cần ảnh mẫu. Tiến độ phân biệt các bước đọc cache, suy luận view còn thiếu, tính điểm và sắp xếp. Cơ chế bảo vệ thao tác dùng chung ngăn các thao tác quét, tìm kiếm và dọn dẹp xung đột. Thay đổi thiết lập sẽ đánh dấu kết quả cũ là đang chờ cập nhật cho đến lần tìm kiếm tiếp theo.

Cơ sở dữ liệu/schema SQLite hiện có được tái sử dụng mà không cần migration làm mất dữ liệu. Các bản ghi Global giữ nguyên chính xác khóa cũ. Các khóa mới mở rộng khóa đó với loại CLS, mã định danh view và `rgb-letterbox-124-116-104-catmullrom-crop65ceil-v1`; khóa cơ sở đã bao gồm SHA-256 của mô hình. Cache được tra cứu độc lập theo từng view và sử dụng khóa dựa trên nội dung ảnh. Tệp đổi tên vẫn tái sử dụng vector sau khi lập chỉ mục lại. Vector bị hỏng được xem là cache miss và được tạo lại. Thay đổi trọng số, ngưỡng hoặc Top-K không làm mất hiệu lực embedding. Bật một view chưa từng được tính có thể yêu cầu suy luận.

Một phiên ONNX được khởi tạo khi cần và dùng chung cho tất cả view còn thiếu trong một thao tác. Ảnh có cache miss được giải mã một lần vào RAM; không cần tạo ảnh tạm hoặc chỉnh sửa ảnh nguồn. Các view có đầu vào sau tiền xử lý giống hệt nhau dùng chung lần suy luận và vector trong RAM. SQLite lưu các bản ghi view có thể truy cập độc lập. Cache RAM có giới hạn tối đa 501 hash nội dung (500 ảnh cộng một ảnh mẫu); cache này cũng tái sử dụng vector giữa các lần tìm kiếm. Cache hit Global và vùng cục bộ, RAM hit, số lần suy luận mới và số lần tái sử dụng view giống hệt được báo cáo riêng; hit đếm số yêu cầu view, không phải số tệp duy nhất. Thống kê tìm kiếm bao gồm ảnh mẫu và các ứng viên đủ điều kiện.

Bốn vector Float32 cần **6,144 byte dữ liệu thô/ảnh**, so với 1,536 byte khi chỉ dùng Global: tăng tối đa 4,608 byte/ảnh, chưa tính overhead của SQLite. Một ảnh chưa có cache ở cả bốn view có thể cần bốn lần suy luận tuần tự (thêm ba lần nếu Global đã được cache). Không sử dụng suy luận song song không giới hạn hay chỉ mục gần đúng. Tìm kiếm khi đã có cache vẫn xác thực tệp/nội dung và checksum mô hình; tổng thời gian bao gồm các thao tác I/O này. Thời gian xử lý đặc trưng bao gồm xác thực ứng viên và trích xuất; thời gian tính điểm/sắp xếp được đo riêng. Bản build debug chậm hơn đáng kể. Membership đã được lưu trong SQLite; snapshot tìm kiếm tạo trong RAM và giới hạn an toàn 500 ảnh không thay đổi.

**Ví dụ:** bắt đầu với Weighted Average và tất cả view, chuẩn bị bộ sưu tập, sau đó tìm kiếm bằng một ảnh chân dung đã cắt. So sánh cùng ảnh mẫu bằng Standard và Balanced; kiểm tra những vùng nào tạo ra điểm cao. Hiệu chỉnh ngưỡng trên các ảnh đã gán nhãn thay vì giả định ngưỡng Global trước đây có cùng ý nghĩa với điểm tổng hợp. Multi-scale không đảm bảo nhận dạng nhân vật hoặc loại bỏ các kết quả dương tính giả do bối cảnh/trang phục.

Phiên bản hiện tại đã bao gồm **Multi-scale Embedding, Multi-scale Retrieval, Cross-view Matching, Combined Similarity Scoring và Multi-reference Retrieval** (trích xuất đặc trưng đa vùng, tìm kiếm đa vùng, so khớp chéo vùng, tính điểm tương đồng kết hợp và tìm bằng nhiều ảnh mẫu). YuNet + SFace đã có luồng riêng trên CLI/desktop để phát hiện, so sánh và nhóm khuôn mặt trong thư mục. Gán danh tính từ mẫu có nhãn, feedback/Rocchio, patch matching và HNSW chưa được triển khai. Xem [hướng dẫn đánh giá và kết quả kiểm chứng thực tế](docs/RETRIEVAL_EVALUATION.md#multi-scale-evaluation) để biết các bài kiểm thử, chỉ số trên dữ liệu đã gán nhãn và các tình huống dữ liệu còn cần đánh giá.

## 7. Hiểu về điểm tương đồng

Engine trích xuất một CLS embedding 384 chiều đã chuẩn hóa từ mỗi ảnh. Độ tương đồng cosine được tính bằng tích vô hướng của hai embedding đã chuẩn hóa.

| Trường | Ý nghĩa |
| --- | --- |
| Reference Image | Ảnh đầu tiên được đưa vào nhóm; không nhất thiết là ảnh có chất lượng cao nhất |
| Image Similarity | Độ tương đồng với ảnh tham chiếu |
| Average Similarity | Độ tương đồng trung bình của các cặp ảnh khác nhau trong nhóm |
| Minimum Similarity | Độ tương đồng thấp nhất giữa các cặp ảnh khác nhau trong nhóm |
| Similarity Matrix | Các giá trị độ tương đồng cosine giữa từng cặp ảnh |
| Threshold | Độ tương đồng tối thiểu cần đạt giữa các thành viên trong nhóm theo thuật toán gom nhóm tham lam hiện tại |

Nhóm chỉ có một ảnh không có độ tương đồng trung bình hoặc tối thiểu giữa các cặp ảnh. Ảnh tham chiếu được hiển thị với điểm `1.0000`. Các điểm khác được làm tròn thành `1.0000` không chứng minh hai tệp ảnh giống hệt nhau.

Các ngưỡng sau chỉ là giá trị khởi đầu để thử nghiệm:

| Ngưỡng | Mục đích sử dụng |
| --- | --- |
| 0.95 | Độ tương đồng thị giác rất nghiêm ngặt |
| 0.80 | Gom nhóm theo độ tương đồng thị giác thông thường |
| 0.60 | Gom nhóm rộng hơn, có nguy cơ cao hơn đưa vào các ảnh không liên quan |

Hãy hiệu chỉnh các ngưỡng này dựa trên bộ dữ liệu của chính bạn. DINOv2 có thể phản ứng với bố cục, bối cảnh, tư thế và phong cách thị giác; đây không phải mô hình chuyên nhận dạng danh tính hoặc phát hiện bản sao chính xác.

## 8. Dữ liệu cục bộ và cấu trúc dự án

```text
image-intelligence/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── .gitignore
├── models/
│   ├── dinov2-small.onnx       # tải riêng
│   └── face_detection_yunet_2026may.onnx # cần cho face_cli
├── output/                    # báo cáo CSV do CLI tạo ra
├── src/
│   ├── lib.rs
│   ├── main.rs
│   ├── model.rs
│   ├── preprocess.rs
│   ├── embedding_cache.rs
│   ├── folder_scan.rs
│   ├── image_retrieval.rs     # xếp hạng chính xác và quy trình truy vấn có cache
│   ├── image_retrieval/tests.rs
│   ├── face_engine/
│   │   ├── mod.rs
│   │   └── yunet.rs
│   └── bin/
│       ├── scan.rs
│       └── face_cli.rs
└── desktop/
    ├── package.json
    ├── package-lock.json
    ├── src/
    │   ├── App.vue
    │   └── components/
    │       ├── FolderScanner.vue
    │       └── ImageRetrieval.vue
    └── src-tauri/
        ├── Cargo.toml
        ├── Cargo.lock
        ├── tauri.conf.json
        └── src/
            ├── lib.rs
            ├── commands.rs
            ├── scan_commands.rs
            └── retrieval_commands.rs
```

Cây thư mục trên chỉ thể hiện các thành phần chính đã biết, không bao gồm mọi tệp được tạo ra hoặc tệp phụ trợ. Cache lưu lâu dài của Desktop được lưu trong `embeddings.db` tại thư mục dữ liệu ứng dụng của Tauri, không nằm trong repository. Trên Windows, đường dẫn thường là `%APPDATA%/<app-identifier>/`; identifier được định nghĩa trong `desktop/src-tauri/tauri.conf.json`.

Để tìm vị trí cache từ Git Bash sau lần quét thành công đầu tiên:

```bash
find "$APPDATA" -name 'embeddings.db' 2>/dev/null
```

Các sản phẩm build (`target/`, `node_modules/`, `dist/`), tệp nhị phân mô hình, tệp CSV được tạo và tệp cơ sở dữ liệu cục bộ không nên được đưa vào hệ thống quản lý phiên bản. Hãy commit các lockfile dependency để đảm bảo khả năng tái lập bản build.

## 9. Kiểm thử và xác minh

Từ thư mục gốc của repository:

```bash
cargo fmt --check
cargo check --lib
cargo test
cargo test --release
```

Từ `desktop/`:

```bash
npm run build
cd src-tauri
cargo check
cargo test --lib
```

Bộ kiểm thử Rust mặc định bao phủ xếp hạng, tái sử dụng cache, đầu vào không hợp lệ, tệp bị thay đổi/thiếu, khả năng tương thích với bộ quét nghiêm ngặt và giới hạn bộ sưu tập mà không cần mô hình ONNX. Kiểm thử tích hợp với mô hình thực cần được chủ động kích hoạt và sử dụng các ảnh được tạo trong thư mục tạm:

```bash
cargo test --test retrieval_model -- --ignored --nocapture
cargo test --release --test retrieval_model -- --ignored --nocapture
cargo test --release --test multiscale_model -- --ignored --nocapture
```

Các lệnh trên yêu cầu `models/dinov2-small.onnx` (hoặc biến môi trường `DINO_MODEL` trỏ đến tệp đó). Chúng in điểm số thực tế, thời gian thực thi khi chưa có/đã có cache (cold/warm) và kiểm tra khả năng tái sử dụng cache lưu lâu dài. Dữ liệu kiểm thử tổng hợp không đo độ chính xác nhận dạng nhân vật.

Script smoke test trình duyệt tùy chọn kiểm tra ba chế độ UI, các tùy chọn loại trừ, xác thực giới hạn tùy chỉnh, xem trước, thao tác sử dụng ảnh kết quả làm ảnh mẫu tiếp theo, trạng thái bận, lỗi, kết quả trống, bố cục và đồng bộ giữa bộ quét/chỉ mục thông qua cầu nối Tauri giả lập. Khởi chạy `npm run dev` trong `desktop`, sau đó chạy `node scripts/smoke-retrieval.mjs` từ terminal thứ hai tại cùng thư mục. Script yêu cầu gói `playwright` được cài đặt bên ngoài và Edge (mặc định), hoặc đặt `BROWSER_CHANNEL=chromium` khi đã cài Chromium. `PLAYWRIGHT_MODULE` có thể trỏ đến URL tệp module ESM Playwright hiện có mà không cần thêm dependency vào dự án. Script này không thay thế kiểm thử IPC/suy luận native.

Quay lại thư mục gốc của repository để kiểm thử CLI. Các bài smoke test thủ công sau cũng hữu ích.

| Mã kiểm thử | Thao tác | Kết quả mong đợi |
| --- | --- | --- |
| TC01 | Chạy suy luận một ảnh | Embedding có 384 chiều |
| TC02 | So sánh một ảnh với chính nó | Điểm xấp xỉ 1.0 |
| TC03 | So sánh hai ảnh hợp lệ | Cosine hữu hạn, xấp xỉ trong khoảng [-1, 1] |
| TC04 | Đảo thứ tự ảnh | Điểm gần như không đổi |
| TC05 | Truyền đường dẫn ảnh không tồn tại | Lỗi tệp và mã thoát CLI khác 0 |
| TC06 | Quét thư mục từ Desktop | Hiển thị tiến độ và kết quả ảnh theo nhóm |
| TC07 | Quét lại thư mục không thay đổi | Tái sử dụng tất cả ảnh hợp lệ; không có embedding mới |
| TC08 | Áp dụng ngưỡng khác | Phân cụm lại mà không suy luận |
| TC09 | Khởi động lại ứng dụng và quét lại | Tái sử dụng cache lưu lâu dài |
| TC10 | Thêm ảnh chưa từng được xử lý | Chỉ tạo embedding mới cho nội dung đó |
| TC11 | Đổi tên hoặc di chuyển ảnh không thay đổi nội dung | Tái sử dụng embedding hiện có dựa trên nội dung |
| TC12 | Thay đổi nội dung ảnh | Tra cache theo hash mới; suy luận nếu chưa có |
| TC13 | Mở rộng ma trận của nhóm nhỏ | Điểm giữa các cặp có tính đối xứng; đường chéo bằng 1.0 |

Ví dụ smoke test CLI:

```bash
./target/release/dinov2-engine.exe "$IMG1" "$IMG1"
./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
./target/release/dinov2-engine.exe "$IMG2" "$IMG1"
./target/release/dinov2-engine.exe "./nonexistent-image.jpg"
echo $?
```

Để đo tổng thời gian thực thi CLI:

```bash
time ./target/release/dinov2-engine.exe "$IMG1" "$IMG2"
```

Thời gian `real` của shell bao gồm thời gian khởi động tiến trình, tải mô hình và xử lý cả hai ảnh. Trường `Inference time` của CLI hiện tại chỉ đo ảnh đầu tiên.

## 10. Xử lý sự cố

### Không nhận diện được lệnh `tauri`

Chạy các lệnh sau trong `desktop/`:

```bash
npm ci
npm run tauri -- --version
```

Nếu không có lockfile, sử dụng `npm install`. Nếu chính dependency CLI bị thiếu trong `package.json`, khôi phục bằng `npm install -D @tauri-apps/cli@2` và kiểm tra các thay đổi dependency. Không cần cài CLI toàn cục.

### Không tìm thấy `link.exe` hoặc lỗi build MSVC

Cài đặt C++ Build Tools và Windows SDK như mô tả trong phần yêu cầu môi trường. Mở lại terminal và xác minh Rust toolchain sử dụng target MSVC.

### Không tìm thấy tệp mô hình hoặc không thể tải mô hình

Kiểm tra `models/dinov2-small.onnx` và SHA-256 của nó. Chạy CLI từ thư mục gốc của repository. Backend Desktop ở chế độ phát triển xác định đường dẫn mô hình từ thư mục mã nguồn dựa trên thư mục manifest tại thời điểm biên dịch; không nên di chuyển tệp thực thi Desktop đã build sang máy khác và kỳ vọng nó tự động tìm thấy mô hình.

### Lỗi `ort-sys v2.0.0-rc.10` / `DirectML.dll` / đường dẫn Windows

Nếu quá trình build thất bại cụ thể do thiếu đường dẫn đích khi sao chép hoặc liên kết `DirectML.dll`, một cách xử lý tạm thời đã được sử dụng trong quá trình phát triển là tạo các thư mục build con dự kiến trước khi build lại:

```bash
cd desktop/src-tauri
mkdir -p target/debug/build/examples target/debug/build/deps
cargo build
```

Chỉ sử dụng cách này đối với lỗi tương ứng và cấu trúc target debug mặc định. Đây là cách xử lý tạm thời, không phải giải pháp chung cho mọi lỗi `ort-sys`. Nếu không thành công, hãy kiểm tra toàn bộ build log, xác minh quá trình tải runtime native, cấu hình compiler và thư mục Cargo target thực tế. Tránh xóa toàn bộ cache build ngay ở bước xử lý sự cố đầu tiên.

### Ảnh thu nhỏ không hiển thị

Sử dụng trình chọn tệp hoặc thư mục của ứng dụng. Xác minh Tauri asset protocol đã được bật và phạm vi quyền dialog/asset cùng cấu hình CSP hiện có cho phép tải các ảnh đã chọn. Không cấp quyền truy cập không giới hạn vào tất cả ổ đĩa chỉ để sửa lỗi xem trước.

## 11. Giới hạn hiện tại và lộ trình phát triển

- Bộ quét Desktop hiện hỗ trợ tối đa 500 ảnh mỗi lần quét.
- Thuật toán phân cụm tham lam dựa trên việc so sánh mọi cặp ảnh có chi phí so sánh bậc hai trong trường hợp xấu nhất và có thể phụ thuộc vào thứ tự xử lý.
- Ma trận tương đồng chỉ được trả về cho các nhóm có tối đa 30 ảnh.
- Tra cứu cache SHA-256 vẫn phải đọc nội dung tệp ảnh trong mỗi lần quét mới.
- Luồng tìm kiếm toàn ảnh dùng DINOv2; Multi-scale tái sử dụng CLS trên bốn vùng, không phải patch matching. Luồng khuôn mặt dùng YuNet + SFace độc lập, trên CLI và desktop.
- SFace đã có căn chỉnh, embedding, so sánh và nhóm mặt trong thư mục; chưa có kho mẫu gán nhãn hay xác nhận danh tính. Nhóm thư mục giới hạn 500 ảnh / 2.000 mặt. Membership và inference cache lưu bền; snapshot tương tác được tạo lại trong phiên từ cache.
- Bộ cài production có thể phân phối và cơ chế xác định đường dẫn tài nguyên mô hình đóng gói kèm chưa được kiểm chứng. Chế độ phát triển từ mã nguồn là cách thiết lập được hỗ trợ trong hướng dẫn này.
- Kế hoạch: tìm kiếm ứng viên bằng HNSW, cache thư viện ảnh/ảnh thu nhỏ có khả năng mở rộng, các mô hình thị giác bổ sung và benchmark trên các thư viện ảnh lớn hơn.

## 12. Tài liệu tham khảo

- [DINOv2](https://github.com/facebookresearch/dinov2)
- [Mô hình DINOv2-Small](https://huggingface.co/facebook/dinov2-small)
- [Bản chuyển đổi mô hình ONNX](https://huggingface.co/onnx-community/dinov2-small-ONNX)
- [ONNX Runtime](https://onnxruntime.ai/)
- [Rust ort 2.0.0-rc.10](https://docs.rs/crate/ort/2.0.0-rc.10)
- [Yêu cầu môi trường Tauri 2](https://v2.tauri.app/start/prerequisites/)
- [Vue](https://vuejs.org/)
