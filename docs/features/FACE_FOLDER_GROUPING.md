# Nhóm ảnh có khuôn mặt tương đồng

> Mô tả implementation; đối chiếu mã nguồn ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

Nguồn: [folder.rs](../../src/face_engine/folder.rs), [face_commands.rs](../../desktop/src-tauri/src/face_commands.rs), [FaceFolderGroups.vue](../../desktop/src/components/FaceFolderGroups.vue).

Trên desktop, mở **Khuôn mặt → Nhóm ảnh theo người** (nhãn UI cập nhật ngày 2026-12-10). Tính năng gợi ý nhóm từ các khuôn mặt giống nhau, chưa xác nhận danh tính. Tính năng dùng YuNet để tìm khuôn mặt, căn chỉnh 112 × 112, rồi dùng SFace tạo đặc trưng 128 chiều; độc lập với phân nhóm toàn ảnh bằng DINOv2.

## Cách dùng

1. Chọn thư viện ở **Thư viện ảnh dùng chung**. Khi có thư viện chung, ô đường dẫn của tab nhóm bị khóa theo nguồn đó; nếu chưa có, tab vẫn cho chọn/dán thư mục riêng.
2. Nhấn **Nhóm ảnh**. Thư mục con cũng được duyệt; JPG/JPEG, PNG, WebP, BMP và TIFF được hỗ trợ. Một ảnh có nhiều mặt được xử lý theo từng mặt.
3. Xem các nhóm, tên ảnh và số thứ tự khuôn mặt. Chuyển **Xem khuôn mặt / Xem ảnh nguồn** hoặc bấm một ảnh để xem ảnh nguồn có đánh dấu mặt tương ứng.
4. Điều chỉnh **Gom rộng hay tách nhóm kỹ hơn?**, rồi nhấn **Cập nhật cách nhóm**. Điểm cosine đã tính được giữ trong RAM nên không cần đọc lại ảnh nguồn hay chạy YuNet/SFace. Nếu đổi thiết lập phát hiện trong **Khi tìm thiếu hoặc nhầm khuôn mặt**, dùng **Tìm lại mặt và nhóm ảnh** để áp dụng; UI nhắc rõ thay đổi nào chưa áp dụng.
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
- Face processing áp dụng EXIF orientation trước inference/crop. Preview toàn ảnh hiện đọc trực tiếp ảnh nguồn (`preview_path = source_path`), không còn tạo bản thu nhỏ cạnh 1024 như tài liệu cũ. Aligned/thumbnail có cache bền vững, tách khỏi ảnh nguồn và dữ liệu xuất CLI.
- Ma trận điểm cosine được giữ trong phiên để nhóm lại, tối đa khoảng 16 MB cho 2.000 mặt. Candidate/kết quả YuNet và vector SFace có [cache SQLite bền vững](../storage/FACE_CACHE.md). Membership đã lưu trong [library chung](../storage/LIBRARY.md); snapshot/ma trận nhóm được tạo lại trong phiên từ dữ liệu tương thích.
- Quét mới chỉ thay kết quả cũ khi hoàn tất. Hủy hoặc lỗi toàn lượt giữ lại kết quả thành công trước; hủy có hiệu lực giữa các bước xử lý. Lỗi từng ảnh/từng mặt được ghi nhận để tiếp tục phần còn lại.
- Sau khi thêm, sửa, đổi tên hoặc xóa ảnh bên ngoài ứng dụng, dùng **Cập nhật thư viện** ở panel chung trước khi nhóm lại; quét mặt trên library chung dùng membership đã lưu. Với nguồn riêng, quét lại thư mục. Nhóm lại chỉ dùng snapshot trước.

## Kiểm thử

Xem [testing](../development/TESTING.md) và [kiểm chứng lịch sử](../archive/FACE_VERIFICATION.md).
