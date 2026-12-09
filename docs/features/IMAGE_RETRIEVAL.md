# Tìm ảnh và nhóm ảnh tương đồng

> Implementation hiện hành, đối chiếu [SearchWorkspace.vue](../../desktop/src/components/SearchWorkspace.vue), [ImageRetrieval.vue](../../desktop/src/components/ImageRetrieval.vue), [FolderScanner.vue](../../desktop/src/components/FolderScanner.vue) và các module liên kết dưới đây, ngày 2026-12-09.

## Sử dụng

1. Màn mặc định là **Tìm kiếm bằng ảnh**. Nhấn **Chọn thư viện** hoặc **Quản lý thư viện**, phân tích **Chỉ nội dung ảnh** hoặc **Ảnh và khuôn mặt**; xem [Desktop](../guides/DESKTOP.md).
2. Chọn/thả ảnh vào **Ảnh mẫu**, chọn **Ảnh tương đồng**. Hộp thoại chính chọn một ảnh; **Dùng nhiều ảnh mẫu → Thêm ảnh mẫu** hỗ trợ tối đa 20 ảnh. Mẫu có thể ở ngoài library. Đổi ảnh chính thay cả tập mẫu; có thể xóa từng mẫu hoặc xóa hết. Import không tự tìm kiếm.
3. Nếu cần, mở **Tùy chọn tìm kiếm**, chỉnh **Tìm rộng hơn → Lọc kỹ hơn** và số kết quả. Mặc định threshold 0.70, tối đa 100 kết quả; advanced có threshold-only, Top-K-only hoặc kết hợp. Threshold trong `[-1,1]`, Top-K nguyên 1–500, preset 10/20/50/100/500.
4. Mặc định ẩn chính path mẫu, chưa ẩn tất cả bản sao SHA-256. Các lựa chọn áp dụng cho mọi mẫu hợp lệ.
5. Nhấn **Tìm kiếm**; kết quả xuất hiện cùng màn, ở bên phải trên cửa sổ rộng và bên dưới trên cửa sổ hẹp. Xem thẻ xếp hạng, điểm, bản sao hash, cảnh báo và preview. **Dùng làm ảnh mẫu** thay cả tập mẫu; **Thêm vào ảnh mẫu** giữ các mẫu cũ.

Chuyển Visual/Face giữ ảnh mẫu và kết quả riêng từng nhánh; không tự bắt đầu tìm. Face chỉ nhận một ảnh mẫu nên bị vô hiệu hóa khi đang chọn nhiều mẫu. Khi đang xử lý, các thao tác đổi ảnh/chế độ bị khóa; có nút hủy. Cập nhật library xóa kết quả cũ nhưng giữ ảnh mẫu để tìm lại. UI dùng các IPC hiện có; backend Search Strategy Router thống nhất vẫn là công việc riêng trong [prompt V1](../development/SEARCH_ROUTER_V1_PROMPT.md).

Trong advanced có multi-scale, bốn cách tính điểm vùng và fusion nhiều mẫu. HYBRID là mặc định nhiều mẫu. Xem [công thức](../algorithms/SIMILARITY_SCORING.md) và [multi-scale, preview, cache vùng](../algorithms/MULTISCALE_RETRIEVAL.md) để hiểu ảnh hưởng của từng thiết lập. Preview vùng là pixel tiền xử lý do Rust sinh; chi tiết nhiều mẫu thuộc mẫu có điểm cặp cao nhất, không phải crop tổng hợp.

## Đọc kết quả

`Đạt điều kiện` đếm trước Top-K; `Kết quả hiển thị` là số thẻ trả về. `Ảnh đã so sánh` không tính ứng viên mất/thay đổi và các trường hợp loại trừ. Xếp hạng độc lập với nhóm ảnh. Các nhãn Rất cao (≥0.95), Cao (≥0.80), Vừa (≥0.65), Thấp (≥0.50), Yếu (<0.50) chỉ là nhãn UI, chưa được hiệu chỉnh.

Đổi thiết lập đánh dấu kết quả đang chờ tìm lại. Đổi trọng số/ngưỡng không làm mất vector cache, nhưng lần tìm tiếp theo vẫn kiểm tra file và model; không chỉ tính lại trên các thẻ cũ. Hủy theo request ID tại checkpoint; không công bố kết quả dở dang, embedding đã lưu được giữ.

## Nhóm ảnh giống nhau

Sau khi library sẵn sàng, mở màn nhóm, bắt đầu ngưỡng 0.80 và nhấn **Nhóm ảnh**. Đổi ngưỡng để nhóm lại từ vector RAM không chạy model. Có thể ẩn singleton, xem điểm với reference, average/minimum và ma trận nhóm ≤30 ảnh. [Thuật toán nhóm](../algorithms/SIMILARITY_SCORING.md) yêu cầu mọi cặp đạt ngưỡng; không tự tạo thư mục hay di chuyển ảnh.

## Phạm vi dữ liệu và giới hạn

- Tối đa 500 ảnh trong snapshot tương tác. Membership bền vững lớn hơn không đồng nghĩa tìm được toàn bộ library lớn.
- Chỉ so ứng viên thuộc snapshot đã chọn, không tìm tùy ý mọi row trong SQLite. Mẫu trùng hash góp một lần; mẫu hỏng được cảnh báo; không còn mẫu hợp lệ thì báo lỗi.
- Ứng viên mất/thay đổi bị bỏ qua. Mẫu thay đổi giữa lượt làm lượt tìm thất bại. Cập nhật library sau thay đổi ngoài ứng dụng; fast mode không nhận biết mọi thay đổi giữ nguyên size/mtime.
- Model còn phải có trên đĩa để xác minh fingerprint. DINOv2 có thể phản ứng với nền/trang phục/bố cục; center crop có thể bỏ chi tiết nhỏ. Chưa có subject detector, background removal hoặc text-to-image search.
- So sánh hai ảnh trực tiếp là luồng riêng chưa dùng SQLite cache; CLI `scan` cũng riêng.

## Code và kiểm thử

[image_retrieval.rs](../../src/image_retrieval.rs) chứa ranking/query validation; [multiscale_retrieval.rs](../../src/multiscale_retrieval.rs), [multireference_retrieval.rs](../../src/multireference_retrieval.rs) điều phối nhiều vùng/mẫu; [retrieval_commands.rs](../../desktop/src-tauri/src/retrieval_commands.rs) chạy worker và giữ guard. Cache chi tiết ở [visual cache](../storage/VISUAL_CACHE.md).

[Testing](../development/TESTING.md) phân biệt unit, ONNX opt-in và mocked UI. [Evaluation](../development/RETRIEVAL_EVALUATION.md) mô tả dữ liệu gán nhãn; các fixture tổng hợp chưa chứng minh cải thiện nhận diện nhân vật.
