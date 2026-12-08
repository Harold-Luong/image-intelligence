# Image Intelligence Desktop

Ứng dụng Tauri + Vue + TypeScript, dùng engine Rust ở thư mục gốc. Các luồng phân tích chạy offline với DINOv2, YuNet và SFace.

## Chạy trên Windows

Chuẩn bị Rust MSVC, Node.js, WebView2 và các model theo [README gốc](../README.vi.md). Từ thư mục `desktop`:

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

Tauri tự chạy Vite ở cổng 1420. Chỉ chạy `npm.cmd run dev` sẽ mở frontend, không có các lệnh Rust native.

## Thư viện dùng chung

Chọn thư mục trong **Thư viện ảnh dùng chung**, chọn phân tích ảnh/mặt/cả hai. Membership, cấu hình và lịch sử được lưu trong SQLite. Các màn tìm ảnh, nhóm ảnh, ảnh trùng và khuôn mặt dùng cùng thư viện. Tạm dừng/hủy có hiệu lực giữa các ảnh; tiếp tục/thử lại từ lịch sử. Clear theo model và dọn cache mồ côi nằm trong phần quản lý có xác nhận.

Xem [hướng dẫn thư viện và schema](../docs/UNIFIED_LIBRARY.vi.md), [face cache](../docs/FACE_CACHE.vi.md) và [kết quả kiểm chứng](../docs/CACHE_HANDOFF.vi.md). Tìm/nhóm hiện vẫn giới hạn 500 ảnh / 2.000 mặt.

## Kiểm tra trước khi bàn giao

```powershell
# Trong desktop/
npm.cmd run build
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
cargo build --locked --manifest-path src-tauri/Cargo.toml
```

Build debug native và frontend đã được kiểm chứng. Bộ cài production cùng model resources trên máy sạch chưa được nghiệm thu.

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
