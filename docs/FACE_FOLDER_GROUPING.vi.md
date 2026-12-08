# Nhóm ảnh có khuôn mặt tương đồng

Trên desktop, mở **Khuôn mặt → Nhóm theo thư mục**. Tính năng dùng YuNet để tìm khuôn mặt, căn chỉnh 112 × 112, rồi dùng SFace tạo đặc trưng 128 chiều. Chức năng này độc lập với phân nhóm toàn ảnh bằng DINOv2.

## Cách dùng

1. Chọn hoặc dán đường dẫn thư mục. Nếu đã chọn thư mục chung của ứng dụng, có thể nhấn **Dùng thư mục chung**.
2. Nhấn **Quét và nhóm khuôn mặt**. Thư mục con cũng được duyệt; JPG/JPEG, PNG, WebP, BMP và TIFF được hỗ trợ. Một ảnh có nhiều mặt được xử lý theo từng mặt.
3. Xem các nhóm, tên ảnh và số thứ tự khuôn mặt. Chuyển **Xem khuôn mặt / Xem ảnh nguồn** hoặc bấm một ảnh để xem ảnh nguồn có đánh dấu mặt tương ứng.
4. Điều chỉnh **Mức giống nhau để vào cùng nhóm**, rồi nhấn **Áp dụng mức nhóm mới**. Điểm cosine đã tính được giữ trong RAM nên không cần đọc lại ảnh nguồn hay chạy YuNet/SFace.
5. Khi có phát hiện sai, nhấn **Loại mặt này khỏi nhóm**. Mặt đã loại có thể được khôi phục trong phần tương ứng bên dưới.

Mặc định chỉ hiển thị nhóm có mặt từ ít nhất hai ảnh nguồn. Bật **Hiện cả mặt chưa có nhóm từ ảnh khác** để xem các trường hợp còn lại. Ảnh không có khuôn mặt và lỗi đọc/xử lý được liệt kê riêng. Một ảnh có nhiều mặt có thể xuất hiện trong nhiều nhóm.

## Ngưỡng và thuật toán

| Thiết lập | Mặc định | Tác dụng |
| --- | ---: | --- |
| Mức lọc khi tìm khuôn mặt (YuNet) | 0.60 | Quyết định khung nào được giữ là khuôn mặt; thay đổi cần quét lại |
| Nhiều kích thước | Bật, tối đa 1280 | Chạy các mức 320/640/1280 phù hợp; giữ cơ chế NMS |
| NMS mỗi mức / toàn cục | 0.30 / 0.30 | Loại khung chồng lấn |
| Mức giống nhau để vào cùng nhóm (SFace) | 0.50 | Mọi cặp mặt trong cùng nhóm phải đạt ngưỡng; chỉ cần nhóm lại |

0.50 là giá trị khởi đầu để thử, chưa được hiệu chỉnh cho bộ ảnh của bạn. Điểm cosine không phải xác suất cùng danh tính. Ngưỡng 0.363 của so sánh hai mặt trên CLI/UI là thiết lập riêng.

Phân nhóm tham lam theo thứ tự đường dẫn ảnh đã sắp xếp và thứ tự kết quả phát hiện. Một mặt chỉ vào nhóm nếu đạt ngưỡng với **tất cả** thành viên. Nếu nhiều nhóm phù hợp, chọn nhóm có điểm thấp nhất với mặt mới cao nhất. Không gộp dây chuyền chỉ vì A giống B và B giống C khi A không đủ giống C. Cách chia nhóm có thể phụ thuộc thứ tự xử lý.

Khuôn mặt đại diện là thành viên có tổng điểm với các thành viên khác cao nhất. Điểm trung bình/thấp nhất trong nhóm chỉ tính các cặp khác nhau; nhóm một mặt không có các chỉ số này. Số nhóm và số thứ tự mặt không phải mã danh tính ổn định. Không tự gán tên hoặc di chuyển ảnh vào thư mục mới.

## Vòng đời và giới hạn

- Tối đa **500 ảnh, 2.000 mặt hợp lệ mỗi lượt**; mỗi ảnh tối đa 100 phát hiện, 40 megapixel và 128 MB. Không âm thầm cắt lấy 500 ảnh đầu khi thư mục vượt giới hạn.
- Ảnh được đọc lần lượt. Model session được tái sử dụng; không giữ toàn bộ ảnh đã giải mã trong RAM.
- Ảnh xem trước đã áp dụng hướng EXIF, cạnh tối đa 1024; thumbnail/căn chỉnh được tạo từ ảnh gốc. Các tệp này nằm trong vùng dữ liệu ứng dụng theo phiên, tách khỏi ảnh nguồn và dữ liệu xuất bởi CLI.
- Ma trận điểm cosine được giữ trong phiên để nhóm lại, tối đa khoảng 16 MB cho 2.000 mặt. Candidate/kết quả YuNet và vector SFace có [cache SQLite bền vững](FACE_CACHE.vi.md); sau khi thoát cần dựng lại snapshot nhóm nhưng có thể dùng lại inference đã lưu. Chưa có chỉ mục thư viện bền vững dùng chung mọi chức năng.
- Quét mới chỉ thay kết quả cũ khi hoàn tất. Hủy hoặc lỗi toàn lượt giữ lại kết quả thành công trước; hủy có hiệu lực giữa các bước xử lý. Lỗi từng ảnh/từng mặt được ghi nhận để tiếp tục phần còn lại.
- Sau khi thêm, sửa, đổi tên hoặc xóa ảnh bên ngoài ứng dụng, cần **Quét lại thư mục**. Nhóm lại sử dụng ảnh chụp trạng thái của lần quét trước.

## Kiểm chứng

- `cargo test --lib`: 81 test đạt, gồm 8 test mới cho phân nhóm mặt, biên ngưỡng, chống gộp dây chuyền, loại/khôi phục, đếm ảnh nguồn, chọn đại diện, cosine, đầu vào không hợp lệ, hủy và duyệt thư mục con.
- `npm run build` và `cargo build --manifest-path desktop/src-tauri/Cargo.toml`: đạt.
- Đã chạy native UI/IPC/ONNX trên bộ thử 5 ảnh gồm ảnh mặt, bản sao trong thư mục con, ảnh trống và tệp ảnh hỏng: 5 mặt hợp lệ, 2 nhóm nhiều ảnh, 1 ảnh không có mặt, 1 ảnh lỗi. Đã kiểm tra mở xem ảnh nguồn, nhóm lại khi một ảnh nguồn tạm thời không còn ở đường dẫn cũ, loại và khôi phục mặt.

Đây là kiểm tra luồng hoạt động, chưa phải đánh giá độ chính xác danh tính trên bộ ảnh có nhãn.
