# Sử dụng Desktop

Setup/build theo [README](../../README.md). Từ `desktop/`, `npm run tauri dev` chạy Vite và backend native; `npm run dev` chỉ frontend. Trên PowerShell dùng `npm.cmd`.

## Thư viện chung

Ứng dụng mở ở **Tìm kiếm bằng ảnh**. Luồng chính: **chọn ảnh → chọn Ảnh tương đồng hoặc Khuôn mặt → bấm Tìm kiếm**. Chọn ảnh và đổi chế độ không tự tìm. Nút **Chọn thư viện / Quản lý thư viện** mở phần quản lý, có thể thu gọn để tập trung vào kết quả. Khi có nhiều mặt trong ảnh mẫu, hệ thống cho chọn mặt trước khi tiếp tục tìm.

Trong **Thư viện ảnh dùng chung**, mở **Tùy chọn phân tích** để chọn ảnh/mặt/cả hai, đệ quy và strict SHA-256. Chọn và quét thư mục; khi xong các màn dùng cùng membership. Chuyển màn không tự discovery lại. **Đổi thư viện** thay nguồn sau khi lượt mới hoàn tất; hủy hộp thoại giữ nguồn cũ. Lỗi toàn lượt/hủy giữ library thành công trước, lỗi từng ảnh hiển thị trong Chi tiết.

**Cập nhật thư viện** dùng sau thêm/sửa/xóa/đổi tên ngoài ứng dụng. **Lịch sử** có tiếp tục/thử lại và xem lỗi theo công đoạn. Pause/cancel chờ ranh giới xử lý ảnh. Membership, cấu hình và lịch sử được giữ qua restart; gallery/query và ma trận tương tác vẫn theo phiên. Xem [Library](../storage/LIBRARY.md) để biết đầy đủ hành vi resume/retry và maintenance.

## Chọn công cụ

| Nhu cầu | Màn và hướng dẫn |
| --- | --- |
| Tìm/nhóm ảnh theo nội dung | [Image retrieval](../features/IMAGE_RETRIEVAL.md) |
| Phát hiện, căn chỉnh, xem embedding, so sánh mặt | **Công cụ khuôn mặt**; chọn ảnh A/B, chọn mặt và so sánh. Tối đa 2.500 cặp mỗi lượt; threshold so sánh ban đầu 0.363 |
| Tìm ảnh chứa mặt giống mẫu | [Face search](../features/FACE_SEARCH.md) |
| Nhóm khuôn mặt tương đồng | [Face grouping](../features/FACE_FOLDER_GROUPING.md) |
| Xem bản trùng, chọn bản giữ và dọn | [Duplicate detection](../features/DUPLICATE_DETECTION.md) |
| So sánh toàn ảnh A/B riêng | **So sánh ảnh**, tính cosine DINOv2; chưa dùng cache library |

Xem ảnh bằng picker và preview hiện có; không nhập URL mạng để phân tích. Ảnh nguồn không bị sửa bởi inference. Riêng dọn bản trùng có bước xác nhận chuyển tệp vào Thùng rác; đây là thao tác thay đổi file có chủ đích.

## Khi thiếu kết quả

Kiểm tra library đã chạy đúng mode, số ảnh nằm trong giới hạn, các lỗi trong Chi tiết và model có sẵn. Library chỉ mặt vẫn phục vụ duplicate detection nhưng không có vector DINOv2 để tìm nội dung. Library lớn hơn 500 ảnh vẫn xem danh sách phân trang được, cần chọn thư mục nhỏ hơn cho các công cụ tương tác hiện tại.

Giảm threshold không chứng minh cùng người. Với ảnh minh họa/che khuất/góc nhìn khác, cần đánh giá riêng. [Troubleshooting](TROUBLESHOOTING.md) xử lý lỗi môi trường/model/preview; [implementation status](../development/IMPLEMENTATION_STATUS.md) ghi các giới hạn chưa giải quyết.
