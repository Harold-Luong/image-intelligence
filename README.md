# Image Intelligence

Ứng dụng phân tích ảnh cục bộ bằng Rust, ONNX Runtime, Tauri 2 và Vue 3. DINOv2 phục vụ tìm/nhóm ảnh; YuNet + SFace phục vụ phát hiện, so sánh và tìm khuôn mặt. Phân tích không cần dịch vụ AI đám mây.

## Tính năng chính

- Tìm bằng 1–20 ảnh mẫu, xếp hạng cosine, threshold/Top-K; tùy chọn multi-scale và fusion nhiều mẫu.
- Nhóm ảnh hoặc khuôn mặt tương đồng; xem ảnh nguồn và chi tiết điểm.
- Phát hiện bản sao SHA-256 và biến thể toàn ảnh; đề xuất bản giữ, chuyển bản trùng vào Thùng rác sau xác nhận.
- Thư viện SQLite lưu membership, cache và lịch sử; indexing tăng dần, tạm dừng/tiếp tục/thử lại, phân trang và clear cache theo model.
- Desktop và các CLI trích xuất embedding, quét/xuất CSV, xử lý mặt và quản lý library.

## Công nghệ và môi trường

Rust edition 2024, `ort = 2.0.0-rc.10`, `image`, SQLite qua `rusqlite` bundled; Tauri 2, Vue 3, TypeScript, Vite và npm. Phiên bản dependency nằm trong [Cargo.toml](Cargo.toml), [package.json](desktop/package.json) và lockfile.

Quy trình hiện được kiểm chứng trên Windows x64. Cần Git/Git Bash, Rust stable MSVC hỗ trợ edition 2024, Visual Studio C++ Build Tools với Windows SDK, WebView2 và Node.js/npm. Vite trong lockfile yêu cầu Node `^20.19.0 || >=22.12.0`; xem [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) và [Vite prerequisites](https://vite.dev/guide/). Không cần Python, PyTorch hay SQLite cài riêng.

Các lệnh dưới dùng **Git Bash**, từ root repository trừ khi có `cd`. Trong PowerShell dùng `npm.cmd`; không chép cú pháp nối dòng Bash sang PowerShell.

## Clone và tải model

```bash
git clone https://github.com/Harold-Luong/image-intelligence.git
cd image-intelligence
mkdir -p models
curl -fL --retry 3 -o models/dinov2-small.onnx \
  https://huggingface.co/onnx-community/dinov2-small-ONNX/resolve/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx
curl -fL --retry 3 -o models/face_detection_yunet_2026may.onnx \
  https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2026may.onnx
curl -fL --retry 3 -o models/face_recognition_sface_2021dec.onnx \
  https://media.githubusercontent.com/media/opencv/opencv_zoo/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx
```

Xác minh đủ ba model trước khi chạy:

```bash
sha256sum -c - <<'SHA256'
6266c3cd72db6953cecdcbfeab9422a9f783d96f1a4e296ba70ffbac43b54a18  models/dinov2-small.onnx
ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0  models/face_detection_yunet_2026may.onnx
0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79  models/face_recognition_sface_2021dec.onnx
SHA256
```

Cả ba dòng phải báo `OK`. Hai URL OpenCV dùng nhánh `main`, vì vậy checksum là điều kiện bắt buộc; không tự thay checksum nếu upstream đổi file. Dùng URL `media` để tải binary, tránh lưu Git LFS pointer. [Nguồn, kích thước, hợp đồng model và phạm vi xác minh](docs/architecture/AI_MODELS.md).

## Dependencies, build và chạy Desktop

```bash
cargo check --locked --lib
cd desktop
npm ci
npm run build
cargo check --locked --manifest-path src-tauri/Cargo.toml
npm run tauri dev
```

Cargo tự lấy dependency/runtime cần thiết; lần setup đầu cần mạng. `npm ci` dùng lockfile đã có. Từ `desktop/`, chạy `npm run tauri dev -- --release` để dùng backend tối ưu; `npm run tauri build` tạo bundle theo cấu hình hiện tại nhưng **chưa nghiệm thu phân phối model và chạy trên máy sạch**. Chỉ chạy `npm run dev` không có backend Tauri.

## CLI cơ bản

Từ root repository, thay đường dẫn ví dụ bằng ảnh/thư mục của bạn:

```bash
cargo run --locked --release --bin dinov2-engine -- "C:/images/a.jpg" "C:/images/b.jpg"
cargo run --locked --release --bin scan -- "C:/images" 0.80
cargo run --locked --release --bin face_cli -- inspect
cargo run --locked --release --bin library_cli -- index data "C:/images" --strict
```

`scan` xuất `output/groups.csv` và `output/similarity.csv`, dùng luồng riêng không có cache Desktop. `library_cli` ghi vào cache directory được truyền (`data` trong ví dụ). [Cú pháp và giới hạn CLI](docs/guides/CLI.md).

## Kiểm thử cơ bản

```bash
cargo test --locked
cargo test --locked --manifest-path desktop/src-tauri/Cargo.toml --lib
cd desktop
npm run build
```

Test ONNX và Recycle Bin được bỏ qua theo mặc định; xem [testing](docs/development/TESTING.md) để chọn đúng bài kiểm tra.

## Giới hạn quan trọng

- Tìm/nhóm và kiểm tra bản trùng tương tác giới hạn 500 ảnh; tìm/nhóm mặt tối đa 2.000 mặt. Indexing lưu bền lớn hơn không bỏ các guard này.
- Cosine không phải xác suất cùng danh tính. Chưa có named identity gallery, hybrid DINOv2–SFace, HNSW/ANN hoặc feedback learning.
- Fast indexing có thể bỏ sót thay đổi giữ nguyên size/mtime; strict mode tính lại SHA-256. Cập nhật thư viện khi sửa ảnh ngoài ứng dụng.
- Chưa có benchmark độ chính xác danh tính trên dữ liệu có nhãn hoặc nghiệm thu 50k–100k ảnh thực khác nội dung; production packaging chưa được xác minh.

## Tài liệu chi tiết

[Mục lục docs](docs/README.md) · [Desktop](docs/guides/DESKTOP.md) · [Troubleshooting](docs/guides/TROUBLESHOOTING.md) · [Implementation status](docs/development/IMPLEMENTATION_STATUS.md) · [Roadmap](docs/development/ROADMAP.md) · [Báo cáo audit](docs/development/DOCUMENTATION_AUDIT.md)
