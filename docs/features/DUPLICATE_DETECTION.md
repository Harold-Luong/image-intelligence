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
