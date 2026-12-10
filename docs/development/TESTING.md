# Kiểm thử

Đây là hướng dẫn chạy, không phải tuyên bố mọi lệnh đã chạy. [Báo cáo audit](DOCUMENTATION_AUDIT.md) và [implementation status](IMPLEMENTATION_STATUS.md) ghi kết quả thực tế. Các block bash dùng Git Bash; PowerShell dùng `npm.cmd`.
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
cargo test --release --test multireference_model -- --ignored --nocapture
```

Các lệnh trên yêu cầu `models/dinov2-small.onnx` (hoặc biến môi trường `DINO_MODEL` trỏ đến tệp đó). Chúng in điểm số thực tế, thời gian thực thi khi chưa có/đã có cache (cold/warm) và kiểm tra khả năng tái sử dụng cache lưu lâu dài. Dữ liệu kiểm thử tổng hợp không đo độ chính xác nhận dạng nhân vật.

Script smoke test trình duyệt tùy chọn kiểm tra ba chế độ UI, các tùy chọn loại trừ, xác thực giới hạn tùy chỉnh, xem trước, thao tác sử dụng ảnh kết quả làm ảnh mẫu tiếp theo, trạng thái bận, lỗi, kết quả trống, bố cục và đồng bộ giữa bộ quét/chỉ mục thông qua cầu nối Tauri giả lập. Khởi chạy `npm run dev` trong `desktop`, sau đó chạy `node scripts/smoke-retrieval.mjs` từ terminal thứ hai tại cùng thư mục. Script yêu cầu gói `playwright` được cài đặt bên ngoài và Edge (mặc định), hoặc đặt `BROWSER_CHANNEL=chromium` khi đã cài Chromium. `PLAYWRIGHT_MODULE` có thể trỏ đến URL tệp module ESM Playwright hiện có mà không cần thêm dependency vào dự án. Script này không thay thế kiểm thử IPC/suy luận native.

Kiểm thử UI Khuôn mặt dùng cùng môi trường Playwright/Edge và Vite. Từ root, chạy `node desktop/scripts/smoke-face-ui.mjs`; có thể đặt `SMOKE_URL` nếu không dùng `http://localhost:1420`. Script giả lập IPC và ảnh SVG, kiểm tra chọn mặt, tìm/tái sử dụng/quét lại, phân trang, xem ảnh lớn, hủy/lỗi/kết quả trống, lớp đánh dấu, ba chế độ so sánh, loại/khôi phục, ảnh đã phân tích, nhóm lại, cache, bàn phím và tràn ngang ở 800/1280 px. Screenshot ghi vào `output/face-ui-*.png`. Không chạy model hay thay đổi ảnh thật; không thay thế kiểm thử native. Ngày 2026-12-10: script này và `npm.cmd run build` đã đạt trên Windows/Edge.

Quay lại root để kiểm thử CLI. Chuẩn bị `IMG1` và `IMG2` theo [CLI](../guides/CLI.md), build release trước khi chạy trực tiếp executable. Các bài smoke test thủ công sau là kỳ vọng cần kiểm tra, không phải kết quả đã chạy:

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

Kiểm tra formatting backend riêng bằng `cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --check`. Có thể dùng `cargo clippy --lib --tests --examples` khi thay Rust. Test Recycle Bin native được `#[ignore]`, không chạy `--ignored` toàn bộ backend trên phiên chứa ảnh người dùng. Browser smoke giả lập gồm `smoke-retrieval.mjs`, `smoke-shared-library.mjs`, `smoke-duplicates.mjs`; không thay thế native IPC/ONNX.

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


## Smoke test native với dữ liệu riêng

Không gắn script kiểm thử vào phiên ứng dụng chứa dữ liệu đang dùng. Chạy ứng dụng với:

- `IMAGE_INTELLIGENCE_DATA_DIR`: đường dẫn tuyệt đối tới root thử nghiệm mới; database ở `data/`, artifact ở `local/`.
- `WEBVIEW2_USER_DATA_FOLDER`: thư mục WebView2 riêng.
- `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9251`.

Sau đó đặt `LIBRARY_SMOKE_DATA` bằng root thử nghiệm, `LIBRARY_SMOKE_IMAGES` trỏ tới fixture nhỏ có mặt hợp lệ và đúng một ảnh hỏng. `PLAYWRIGHT_MODULE` là đường dẫn module Playwright cục bộ, hoặc dùng package `playwright` đã cài. Chạy từ root repository:

```powershell
node desktop/scripts/smoke-library.mjs
# Dừng/mở lại cùng ứng dụng và data root trước lượt warm:
node desktop/scripts/smoke-library.mjs --warm
```

Thêm `--maintenance` để thử clear và tạo lại từng loại cache trên database thử nghiệm. Script kiểm tra inference counters, pause/cancel/resume, nút cập nhật, chi tiết lỗi, storage, xác nhận và bố cục 640/1280px. Report và screenshot được ghi trong `LIBRARY_SMOKE_DATA`. Chỉ cần fixture nhỏ để kiểm tra chức năng; benchmark quy mô lớn là tùy chọn.
