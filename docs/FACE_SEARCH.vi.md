# Tìm ảnh chứa nhân vật bằng ảnh mẫu

Mở **Khuôn mặt → Tìm nhân vật**. Tính năng dùng YuNet tìm mặt và SFace so sánh từng khuôn mặt, độc lập với tìm ảnh toàn cảnh bằng DINOv2 và nhóm mặt theo thư mục.

1. **Chọn ảnh mẫu**: ứng dụng tự tìm mặt. Có thể dán đường dẫn rồi nhấn **Tìm mặt trong ảnh mẫu**.
2. Bấm một hoặc nhiều mặt muốn tìm. **Không chọn mặt nào thì dùng tất cả mặt hợp lệ trong ảnh mẫu.** Nếu mẫu có A và B, ảnh chứa A **hoặc** B đều có thể xuất hiện; không yêu cầu cùng có cả hai.
3. Chọn thư viện ảnh, bao gồm thư mục con, rồi nhấn **Quét thư viện và tìm nhân vật**.
4. Kết quả là các ảnh có ít nhất một mặt đạt mức giống nhau, sắp xếp điểm cao trước. Mỗi đường dẫn ảnh chỉ xuất hiện một lần; điểm của ảnh là điểm cặp mặt cao nhất. Bấm để xem ảnh đúng tỷ lệ, mặc định không đánh dấu. Bật **Hiện vị trí khuôn mặt phù hợp** khi muốn xem khung và ảnh cắt các mặt phù hợp, cùng mặt mẫu giống nhất.
5. Đổi mức giống nhau hoặc chọn lại mặt mẫu, rồi nhấn tìm để cập nhật. Thư viện đã quét được dùng lại; các đặc trưng mặt mẫu được tính khi cần và giữ trong phiên.

## Điều chỉnh phạm vi tìm

| Thiết lập | Khi nào dùng | Cần quét lại? |
| --- | --- | --- |
| Mức giống nhau tối thiểu, ban đầu 0.50 | Giảm để lấy thêm ảnh; tăng nếu lẫn nhân vật khác | Không |
| Chọn mặt mẫu | Chọn riêng một/vài nhân vật; bỏ chọn hết để dùng tất cả | Không |
| Bỏ ảnh mẫu và các bản sao y hệt | Loại ảnh trùng nội dung SHA-256 với mẫu, kể cả tên khác | Không |
| Mức lọc khi tìm mặt, ban đầu 0.60 | Giảm khi bỏ sót mặt; tăng khi nhận nhầm nền/đồ vật | Tìm lại mặt mẫu và quét lại thư viện |
| Tìm mặt ở nhiều kích thước / kích thước ảnh | Thử khi mặt nhỏ hoặc khó phát hiện; có thể chậm hơn | Tìm lại mặt mẫu và quét lại thư viện |
| Thêm, sửa, xóa ảnh trong thư viện | Làm mới dữ liệu và ảnh xem trước | Nhấn **Quét lại thư viện và tìm** |

Điểm giống nhau không phải xác suất cùng danh tính. Ngưỡng 0.50 là giá trị để bắt đầu thử, chưa hiệu chỉnh theo dữ liệu của bạn. Có thể nhận nhầm hoặc bỏ sót, đặc biệt với mặt che khuất, góc nhìn khác hoặc nhân vật minh họa.

## Dữ liệu và giới hạn

- Quét tối đa 500 ảnh và 2.000 mặt hợp lệ; mỗi ảnh tối đa 100 phát hiện, 40 triệu điểm ảnh, 128 MB. Thư mục vượt giới hạn được báo lỗi.
- JPG/JPEG, PNG, WebP, BMP và TIFF; không theo liên kết thư mục. Ảnh không có mặt và lỗi từng ảnh được tính riêng; lỗi xử lý có chi tiết trên UI.
- Thư viện tìm nhân vật có dữ liệu riêng với tab nhóm thư mục. Quét để tìm không thay kết quả nhóm và ngược lại. Không cần tính ma trận so sánh giữa mọi mặt thư viện.
- Candidate YuNet, kết quả phát hiện và vector SFace được lưu trong SQLite; ảnh căn chỉnh/thumbnail có cache riêng. Snapshot kết quả tìm kiếm vẫn theo phiên. Mở lại ứng dụng cần chọn/quét thư mục, nhưng dữ liệu tương thích được dùng lại mà không chạy AI. Tìm lại duyệt tất cả mặt thư viện; UI chia trang 24 ảnh.
- Đổi ngưỡng so sánh không chạy AI. Áp dụng ngưỡng phát hiện mới dùng lại candidate cache trong độ bao phủ; mặt mới có thể cần SFace. Bật kiểm tra SHA-256 trong **Bộ nhớ đệm khuôn mặt** nếu cần xác minh toàn bộ nội dung file. Xem [hướng dẫn cache](FACE_CACHE.vi.md).
- Quét mới chỉ thay dữ liệu thư viện sau khi thành công. Hủy/lỗi toàn lượt giữ lần quét thành công trước. Nếu quét đã hoàn tất rồi hủy tìm kiếm, dữ liệu vừa quét vẫn có thể dùng lại.
- Ảnh gốc được giữ nguyên. Đây là tìm theo khuôn mặt tương đồng, chưa có kho tên/danh tính được xác nhận.
- Ảnh toàn cảnh đọc trực tiếp từ file gốc và giữ tỷ lệ; backend chỉ sinh crop khuôn mặt. File bị thay đổi/xóa bên ngoài ứng dụng cần cập nhật lại thư viện.

Mã chính: [search.rs](../src/face_engine/search.rs), [folder.rs](../src/face_engine/folder.rs), [FaceLibrarySearch.vue](../desktop/src/components/FaceLibrarySearch.vue).

## Kiểm chứng luồng

- Unit test kiểm tra lựa chọn rỗng dùng tất cả mặt hợp lệ, tìm theo bất kỳ mặt mẫu nào, chỉ trả mỗi ảnh một lần, thứ tự theo điểm cao nhất, biên ngưỡng, loại bản sao mẫu, đầu vào lỗi và hủy. Có kiểm tra thư viện tìm và nhóm thư mục giữ dữ liệu độc lập, không mất kết quả cũ khi quét lỗi/hủy.
- Frontend TypeScript/Vite, `cargo check` và build desktop đạt.
- Đã chạy native UI/IPC/ONNX với mẫu có 2 mặt và thư viện 5 ảnh: 5 mặt hợp lệ, 1 ảnh trống và 1 ảnh hỏng. Mức 0.50 trả 3 ảnh; mức 0.90 trả 2 bản sao mẫu. Kết quả dùng tất cả mặt bằng hợp kết quả tìm riêng từng mặt.
- Đã kiểm tra chọn mặt trên UI, khung mặt trong ảnh kết quả, bỏ bản sao mẫu, từ chối mã thư viện cũ và hủy quét giữ dữ liệu cũ. Tìm lại vẫn chạy sau khi tạm đổi tên ảnh nguồn trong bộ thử, xác nhận dùng dữ liệu trong phiên.

Các kiểm tra này xác nhận luồng hoạt động; chưa phải benchmark độ chính xác danh tính trên dữ liệu có nhãn.
