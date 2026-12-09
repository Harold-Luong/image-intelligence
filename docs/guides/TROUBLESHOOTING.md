# Xử lý sự cố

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
