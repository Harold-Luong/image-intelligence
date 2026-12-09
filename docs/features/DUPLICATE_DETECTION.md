# Phát hiện bản trùng, chọn bản giữ và dọn ảnh

> Mô tả implementation; đối chiếu mã nguồn ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

```mermaid
flowchart TD
    A["Danh sách tệp từ lần quét chung"] --> B["Đọc tệp, tính SHA-256"]
    B --> C["Gom bản sao có cùng nội dung tệp"]
    B --> D["Tạo đặc trưng cấu trúc và chất lượng cho nội dung khác nhau"]
    D --> E["Đối chiếu tỷ lệ ảnh, dHash, màu, alpha và SSIM"]
    C --> F["Nhóm bản trùng"]
    E --> F
    F --> G["Đề xuất bản giữ lại"]
    G --> H["Người dùng xem và xác nhận"]
    H --> I["Kiểm tra phiên quét, đường dẫn, hash và bản giữ"]
    I --> J["Chuyển các bản được chọn vào Thùng rác"]
    J --> K["Báo thành công hoặc lỗi từng tệp"]
    K --> L["Tự cập nhật nguồn chung"]
```

### Hai loại bản trùng

- **Exact:** SHA-256 nội dung tệp giống nhau. Không suy ra từ điểm cosine bằng 1.
- **Visual:** toàn ảnh gần như giống nhau nhưng có thể khác độ phân giải, định dạng hoặc mức nén. Bộ kiểm tra này không dùng mô hình AI.

Visual matching hiện xử lý hướng EXIF, tạo mẫu RGBA 128 × 128 và kết hợp các điều kiện:

| Tiêu chí | Điều kiện hiện tại |
| --- | --- |
| Tỷ lệ khung hình | Chênh lệch tương đối không quá 1% |
| dHash 64-bit | Khoảng cách Hamming không quá 10 bit |
| Sai khác RGBA trung bình đã chuẩn hóa | Không quá 0,025 |
| SSIM trung bình của 256 ô, mỗi ô 8 × 8 pixel | Ít nhất 0,97 |
| SSIM từng ô | Không ô nào dưới 0,65; tối đa 12 ô dưới 0,90 |
| Sai khác cục bộ | Mỗi ô còn phải qua kiểm tra màu và alpha |

Mỗi phiên bản nội dung mới phải khớp với tất cả phiên bản đã có trong nhóm, tránh ghép lan truyền A–B–C. Các ngưỡng này là quy tắc kỹ thuật, không phải xác suất cùng ảnh.

### Cách đề xuất bản giữ

- Đo độ nét bằng năng lượng Laplacian trên ảnh resize 512 × 512 có làm mượt nhẹ.
- Ưu tiên nhóm bản đạt ít nhất 90% độ nét tốt nhất; trong nhóm này ưu tiên số pixel lớn hơn, rồi thông tin lượng tử hóa JPEG cho thấy ít mất dữ liệu hơn.
- Dùng độ nét, độ phân giải và đường dẫn để phân định các trường hợp còn lại. Với bản sao y hệt, chất lượng như nhau nên chọn theo đường dẫn.
- Người dùng có thể thay đổi đề xuất. Kích thước tệp lớn hơn không tự động có nghĩa là chất lượng tốt hơn.

### Kiểm soát việc dọn ảnh

Backend chỉ chấp nhận nhóm thuộc phiên kiểm tra hiện tại và ảnh giữ lại nằm trong nhóm. Trước khi chuyển, kiểm tra lại hash của các tệp, giữ một bản đã xác minh, loại đường dẫn ngoài thư mục, liên kết và junction. Đổi nguồn chung làm phiên dọn cũ mất hiệu lực.

Chuyển tệp bằng `trash` vào Thùng rác Windows sau xác nhận; không có đường xử lý dự phòng xóa vĩnh viễn. Lỗi một phần được ghi nhận và nguồn chung được cập nhật lại. Kiểm tra ảnh trùng đọc lại tệp để xác minh nội dung, nhưng không duyệt lại cây thư mục.

Tệp không giải mã được, TIFF, ảnh động thuộc các định dạng được kiểm tra, tệp quá 128 MB hoặc ảnh quá 40 megapixel có thể chỉ được xét exact-hash với thông báo. Bộ giải mã visual có giới hạn cấp phát 256 MiB.

Mã nguồn: [duplicates.rs](../../src/duplicates.rs), [duplicates/visual.rs](../../src/duplicates/visual.rs), [duplicate_commands.rs](../../desktop/src-tauri/src/duplicate_commands.rs).

## Sử dụng và giới hạn chất lượng

Chuẩn bị library chung rồi mở **Ảnh trùng lặp → Kiểm tra ảnh trùng**. Xem nhóm **Trùng file (SHA-256)** và **Cùng ảnh · Khác phiên bản**, chọn bản **Giữ lại**, kiểm tra danh sách trước khi xác nhận chuyển vào Thùng rác. Tổng dung lượng bản trùng tính trên các file đang được chọn dọn, thay đổi theo keeper; chuyển vào Thùng rác chưa giải phóng dung lượng ngay. Có thể khôi phục bằng Windows Recycle Bin.

Mỗi candidate và keeper được kiểm tra theo SHA riêng trước khi chuyển, rồi candidate được kiểm tra lại ngay trước thao tác; visual variants không cần chung hash. Lỗi một phần được báo, dữ liệu cleanup cũ bị vô hiệu và UI thử cập nhật library; cache embedding vẫn giữ. Không có fallback xóa vĩnh viễn và không tự dọn nhóm tương đồng AI.

Thông số local tile bổ sung trong source: color error trung bình tối đa 0.08, alpha error 0.02; SSIM dùng `C1=0.0001`, `C2=0.0009` trên luma chuẩn hóa. RGB được xử lý với alpha trước filtering để màu ẩn không chi phối matching. Không chuẩn hóa color profiles.

Heuristic keeper không phục hồi được lịch sử chỉnh sửa: JPEG lưu thành PNG, upscale, sharpen, noise hay nén trước đó có thể làm sai đề xuất. Tệp lớn nhất hoặc PNG không đảm bảo tốt nhất. Crop, đổi chủ thể/watermark và tương đồng ngữ nghĩa không phải mục tiêu matching; chỉnh sửa nhỏ có thể bị bỏ qua và nén mạnh có thể làm bỏ sót duplicate. Animated PNG/WebP, TIFF, ảnh không giải mã được hoặc vượt guard được báo exact-only khi áp dụng được.

Kiểm thử [duplicates/tests.rs](../../src/duplicates/tests.rs) gồm generated PNG/BMP/WebP/JPEG variants, resize, JPEG quality, bản lớn nhưng mờ, khác chủ thể/màu/alpha/crop, EXIF, chống gộp bắc cầu và revalidation/partial failures. [Browser smoke](../../desktop/scripts/smoke-duplicates.mjs) dùng Tauri giả lập. Đây là regression fixtures, chưa phải labeled photo benchmark; [kết quả lần audit](../development/IMPLEMENTATION_STATUS.md).
