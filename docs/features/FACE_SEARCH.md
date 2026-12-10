# Tìm ảnh chứa nhân vật bằng ảnh mẫu

> Mô tả implementation; UI đối chiếu mã nguồn ngày 2026-12-10, backend ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

Mở **Khuôn mặt → Tìm ảnh của một người**. Tính năng dùng YuNet tìm mặt và SFace so sánh từng khuôn mặt, độc lập với tìm ảnh toàn cảnh bằng DINOv2 và nhóm mặt theo thư mục.

1. **Chọn ảnh mẫu**: ứng dụng tự tìm mặt. Mở **Dùng đường dẫn ảnh hoặc tìm lại khuôn mặt** để dán đường dẫn và nhấn **Tìm mặt trong ảnh mẫu**, hoặc xử lý lại mẫu.
2. **Chọn người cần tìm**: ban đầu mọi mặt hợp lệ đều có dấu ✓. Bấm một mặt để chỉ dùng mặt đó, rồi bấm thêm mặt khác nếu cần. Bỏ lựa chọn cuối cùng hoặc nhấn **Chọn tất cả khuôn mặt** sẽ dùng tất cả. Nếu mẫu có A và B, ảnh chứa A **hoặc** B đều có thể xuất hiện; không yêu cầu cùng có cả hai. Backend vẫn dùng danh sách ID rỗng để biểu diễn tất cả mặt hợp lệ.
3. **Tìm trong thư viện**: chọn library ở **Thư viện ảnh dùng chung** (mode có mặt để chuẩn bị sẵn); tab tìm dùng cùng membership. Nếu chưa có nguồn chung, tab vẫn cho chọn thư mục riêng. Nhấn **Tìm ảnh**; ứng dụng tự quét khi chưa có snapshot phù hợp hoặc dùng lại dữ liệu đã chuẩn bị. Khi chưa đủ đầu vào, nút bị khóa và có lời nhắc bước còn thiếu.
4. Kết quả là các ảnh có ít nhất một mặt đạt mức giống nhau, sắp xếp điểm cao trước. Mỗi đường dẫn ảnh chỉ xuất hiện một lần; điểm của ảnh là điểm cặp mặt cao nhất. Bấm để xem ảnh đúng tỷ lệ, mặc định không đánh dấu. Bật **Hiện vị trí khuôn mặt phù hợp** khi muốn xem khung và ảnh cắt các mặt phù hợp, cùng mặt mẫu giống nhất.
5. Mở **Điều chỉnh kết quả tìm kiếm** để đổi mức giống nhau hoặc bỏ ảnh mẫu/bản sao y hệt. Chọn lại mặt mẫu hoặc đổi thiết lập rồi nhấn **Tìm ảnh** để cập nhật. Thư viện đã quét được dùng lại; các đặc trưng mặt mẫu được tính khi cần và giữ trong phiên. Nút quét lại nằm trong **Quét lại thư viện và giới hạn xử lý**; thiết lập phát hiện mặt nằm trong **Khi tìm thiếu hoặc nhầm khuôn mặt**.

## Điều chỉnh phạm vi tìm

| Thiết lập | Khi nào dùng | Cần quét lại? |
| --- | --- | --- |
| Mức giống nhau tối thiểu, ban đầu 0.50 | Giảm để lấy thêm ảnh; tăng nếu lẫn nhân vật khác | Không |
| Chọn mặt mẫu | Chọn riêng một/vài nhân vật; bỏ chọn hết để dùng tất cả | Không |
| Bỏ ảnh mẫu và các bản sao y hệt | Loại ảnh trùng nội dung SHA-256 với mẫu, kể cả tên khác | Không |
| Mức lọc khi tìm mặt, ban đầu 0.60 | Giảm khi bỏ sót mặt; tăng khi nhận nhầm nền/đồ vật | Tìm lại mặt mẫu và quét lại thư viện |
| Tìm mặt ở nhiều kích thước / kích thước ảnh | Thử khi mặt nhỏ hoặc khó phát hiện; có thể chậm hơn | Tìm lại mặt mẫu và quét lại thư viện |
| Thêm, sửa, xóa ảnh trong thư viện | Làm mới membership và ảnh xem trước | **Cập nhật thư viện** ở panel chung trước khi tìm lại; nguồn riêng dùng **Quét lại thư viện và tìm** |

Điểm giống nhau không phải xác suất cùng danh tính. Ngưỡng 0.50 là giá trị để bắt đầu thử, chưa hiệu chỉnh theo dữ liệu của bạn. Có thể nhận nhầm hoặc bỏ sót, đặc biệt với mặt che khuất, góc nhìn khác hoặc nhân vật minh họa.

## Dữ liệu và giới hạn

- Quét tối đa 500 ảnh và 2.000 mặt hợp lệ; mỗi ảnh tối đa 100 phát hiện, 40 triệu điểm ảnh, 128 MB. Thư mục vượt giới hạn được báo lỗi.
- JPG/JPEG, PNG, WebP, BMP và TIFF; không theo liên kết thư mục. Ảnh không có mặt và lỗi từng ảnh được tính riêng; lỗi xử lý có chi tiết trên UI.
- Snapshot tìm nhân vật và snapshot nhóm thư mục độc lập, nhưng lấy membership từ thư viện chung và tái sử dụng cùng cache. Quét để tìm không ghi đè kết quả nhóm và ngược lại. Không cần ma trận giữa mọi mặt thư viện để tìm.
- Candidate YuNet, kết quả phát hiện và vector SFace được lưu trong SQLite; ảnh căn chỉnh/thumbnail có cache riêng. Membership đã lưu qua restart; face search phục hồi snapshot cache-only khi library đã phân tích mặt, không quá 500 ảnh và cache tương thích. Query/kết quả tìm vẫn theo phiên. Tìm lại duyệt tất cả mặt thư viện; UI chia trang 24 ảnh.
- Đổi ngưỡng so sánh không chạy AI. Áp dụng ngưỡng phát hiện mới dùng lại candidate cache trong độ bao phủ; mặt mới có thể cần SFace. Bật **Kiểm tra kỹ nội dung tệp mỗi lần quét** trong **Dữ liệu đã lưu và kiểm tra tệp** ở cuối màn Khuôn mặt nếu cần xác minh toàn bộ nội dung file bằng SHA-256. Xem [hướng dẫn cache](../storage/FACE_CACHE.md).
- Quét mới chỉ thay dữ liệu thư viện sau khi thành công. Hủy/lỗi toàn lượt giữ lần quét thành công trước. Nếu quét đã hoàn tất rồi hủy tìm kiếm, dữ liệu vừa quét vẫn có thể dùng lại.
- Ảnh gốc được giữ nguyên. Đây là tìm theo khuôn mặt tương đồng, chưa có kho tên/danh tính được xác nhận.
- Ảnh toàn cảnh đọc trực tiếp từ file gốc và giữ tỷ lệ; backend chỉ sinh crop khuôn mặt. File bị thay đổi/xóa bên ngoài ứng dụng cần cập nhật lại thư viện.

Mã chính: [search.rs](../../src/face_engine/search.rs), [folder.rs](../../src/face_engine/folder.rs), [FaceLibrarySearch.vue](../../desktop/src/components/FaceLibrarySearch.vue).

## Kiểm thử

Xem [testing](../development/TESTING.md) và [kiểm chứng lịch sử](../archive/FACE_VERIFICATION.md).
