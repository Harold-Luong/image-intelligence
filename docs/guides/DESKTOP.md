# Sử dụng Desktop

Setup/build theo [README](../../README.md). Từ `desktop/`, `npm run tauri dev` chạy Vite và backend native; `npm run dev` chỉ frontend. Trên PowerShell dùng `npm.cmd`.

## Thư viện chung

**Thư viện ảnh dùng chung** mặc định thu gọn thành thanh hiển thị thư mục và số ảnh. Nhấn **Quản lý thư viện** để mở các thao tác, danh sách ảnh, lịch sử và cache; nhấn **Thu gọn** để trả lại không gian cho tính năng đang dùng. Thu gọn không dừng lượt quét hoặc xóa trạng thái đang xem; tiến độ, nút tạm dừng/hủy và lỗi vẫn hiện bên ngoài phần quản lý. Khi chưa có thư viện, có thể **Chọn và quét thư mục** ngay trên thanh này.

Trong phần quản lý, mở **Tùy chọn phân tích** để chọn ảnh/mặt/cả hai, đệ quy và strict SHA-256. Chọn và quét thư mục; khi xong các màn dùng cùng membership. Chuyển màn không tự discovery lại. **Đổi thư viện** thay nguồn sau khi lượt mới hoàn tất; hủy hộp thoại giữ nguồn cũ. Lỗi toàn lượt/hủy giữ library thành công trước, lỗi từng ảnh hiển thị trong Chi tiết.

**Cập nhật thư viện** dùng sau thêm/sửa/xóa/đổi tên ngoài ứng dụng. **Lịch sử** có tiếp tục/thử lại và xem lỗi theo công đoạn. Pause/cancel chờ ranh giới xử lý ảnh. Membership, cấu hình và lịch sử được giữ qua restart; gallery/query và ma trận tương tác vẫn theo phiên. Xem [Library](../storage/LIBRARY.md) để biết đầy đủ hành vi resume/retry và maintenance.

## Chọn công cụ

| Nhu cầu | Màn và hướng dẫn |
| --- | --- |
| Tìm/nhóm ảnh theo nội dung | [Image retrieval](../features/IMAGE_RETRIEVAL.md) |
| Tìm mặt trong một ảnh | **Khuôn mặt → Xem mặt trong ảnh**; chọn hoặc thả ảnh, nhấn **Tìm khuôn mặt trong ảnh** |
| So sánh khuôn mặt | **Khuôn mặt → So sánh hai ảnh**; tìm mặt trong từng ảnh A/B, chọn phạm vi rồi **So sánh khuôn mặt**. Tối đa 2.500 cặp mỗi lượt; threshold so sánh ban đầu 0.363 |
| Tìm ảnh chứa mặt giống mẫu | [Face search](../features/FACE_SEARCH.md) |
| Nhóm khuôn mặt tương đồng | [Face grouping](../features/FACE_FOLDER_GROUPING.md) |
| Xem bản trùng, chọn bản giữ và dọn | [Duplicate detection](../features/DUPLICATE_DETECTION.md) |
| So sánh toàn ảnh A/B riêng | **So sánh ảnh**, tính cosine DINOv2; chưa dùng cache library |

Xem ảnh bằng picker và preview hiện có; không nhập URL mạng để phân tích. Ảnh nguồn không bị sửa bởi inference. Riêng dọn bản trùng có bước xác nhận chuyển tệp vào Thùng rác; đây là thao tác thay đổi file có chủ đích.

Trong **Khuôn mặt**, các tác vụ được trình bày bằng thẻ có tên và mô tả; dùng phím mũi tên trái/phải hoặc Home/End để chuyển thẻ. **Ảnh đã phân tích** giữ các kết quả từ xem một ảnh/so sánh trong lần mở ứng dụng hiện tại (tối đa 24 kết quả), cho phép chọn kiểu ảnh cắt/căn chỉnh/cả hai, sắp xếp, loại/khôi phục mặt, dùng làm A/B và xóa kết quả.

**Tùy chỉnh cách tìm mặt và hiển thị** nằm dưới nội dung xem mặt/so sánh. Tại đây vẫn có mức lọc phát hiện, nhiều kích thước, kích thước ảnh, hai mức lọc khung trùng, đặt lại thiết lập và các lớp đánh dấu. Ban đầu chỉ hiện khung và số thứ tự; điểm phát hiện và vị trí mắt/mũi/miệng có thể bật thêm. Thông tin chuẩn bị so sánh và kích thước mặt nằm trong **Thông tin khuôn mặt** trên mỗi thẻ. Trong kết quả so sánh, mở **Xem bảng điểm của tất cả các cặp** để chọn ô xem cặp mặt; danh sách tối đa 100 cặp đạt ngưỡng vẫn có bên dưới. Các thay đổi bố cục này không thay đổi thuật toán hoặc ngưỡng xử lý.

## Khi thiếu kết quả

Kiểm tra library đã chạy đúng mode, số ảnh nằm trong giới hạn, các lỗi trong Chi tiết và model có sẵn. Library chỉ mặt vẫn phục vụ duplicate detection nhưng không có vector DINOv2 để tìm nội dung. Library lớn hơn 500 ảnh vẫn xem danh sách phân trang được, cần chọn thư mục nhỏ hơn cho các công cụ tương tác hiện tại.

Giảm threshold không chứng minh cùng người. Với ảnh minh họa/che khuất/góc nhìn khác, cần đánh giá riêng. [Troubleshooting](TROUBLESHOOTING.md) xử lý lỗi môi trường/model/preview; [implementation status](../development/IMPLEMENTATION_STATUS.md) ghi các giới hạn chưa giải quyết.
