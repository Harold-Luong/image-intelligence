# Multi-scale retrieval

> Mô tả implementation; đối chiếu mã nguồn ngày 2026-12-09. [Trạng thái và kiểm thử](../development/IMPLEMENTATION_STATUS.md).

Nguồn: [multiscale.rs](../../src/multiscale.rs), [multiscale_similarity.rs](../../src/multiscale_similarity.rs), [multiscale_retrieval.rs](../../src/multiscale_retrieval.rs), [ImageRetrieval.vue](../../desktop/src/components/ImageRetrieval.vue).

Mở **Tìm ảnh giống mẫu**, dùng library đã chuẩn bị, chọn ảnh mẫu rồi mở **Tùy chọn nâng cao → Phạm vi so sánh → So sánh thêm các vùng ảnh**. So sánh cơ bản (Standard/Global) vẫn là mặc định và giữ cách tính điểm, khóa cache, các tùy chọn loại trừ và hành vi ngưỡng/Top-K. Multi-scale tìm kiếm chính xác trên cùng bộ sưu tập, không lọc trước theo điểm Global và không sử dụng mô hình bổ sung.

| Vùng ảnh (View) | Pixel đầu vào cho DINOv2-Small |
| --- | --- |
| Global | Pipeline cũ không thay đổi: đổi kích thước cạnh ngắn nhất thành 256 bằng Catmull-Rom, sau đó cắt vùng trung tâm 224×224 với tọa độ nguyên. |
| Full Image | Đưa toàn bộ ảnh vào khung 224×224, giữ nguyên tỷ lệ khung hình, làm tròn kích thước về số nguyên và căn giữa với vùng đệm letterbox RGB `(124,116,104)`. |
| Upper Region | Toàn bộ chiều rộng, lấy `ceil(height × 0.65)` hàng pixel đầu tiên, sau đó áp dụng cùng pipeline letterbox. |
| Lower Region | Toàn bộ chiều rộng, lấy `ceil(height × 0.65)` hàng pixel cuối cùng, sau đó áp dụng cùng pipeline letterbox. |

Upper/Lower chồng lấn khoảng 30%; điều này không có nghĩa chủ thể hoặc khuôn mặt nằm trong các vùng đó. Mỗi vùng cao ít nhất một pixel. Tất cả các view sử dụng quy trình chuẩn hóa ImageNet RGB/CHW hiện có và tạo vector CLS 384 chiều đã được xác thực, có giá trị hữu hạn và chuẩn hóa L2. Tỷ lệ cắt, màu vùng đệm và trọng số mặc định đang ở giai đoạn thử nghiệm.

**Điều khiển và xem trước.** Có thể bật Full/Upper/Lower độc lập; Global vẫn luôn khả dụng. **Xem các vùng ảnh mẫu** hiển thị các pixel 224×224 thực tế trước khi chuẩn hóa do Rust tạo ra, kèm giới hạn vùng ảnh nguồn, kích thước sau khi resize, vùng cắt và vùng đệm. Ảnh gốc vẫn nằm trong bảng truy vấn. Thẻ kết quả hiển thị điểm cuối cùng, điểm Global và cặp view được phép so sánh có điểm cao nhất. **Xem chi tiết điểm và vùng** mở bảng điểm và các vùng ảnh đặt cạnh nhau. Ảnh xem trước được đọc từ tệp hiện tại; hãy lập chỉ mục lại nếu tệp đã thay đổi kể từ lần tìm kiếm.

| Chiến lược | Công thức chính xác / hành vi |
| --- | --- |
| Global Only | Cosine Global-to-Global ban đầu. Các view bổ sung đã bật vẫn khả dụng để chẩn đoán. |
| Weighted Average (mặc định Multi-scale) | Tổng cosine của các cặp cùng view theo trọng số Global/Full/Upper/Lower, ban đầu là `0.30 / 0.30 / 0.25 / 0.15`. Các trọng số hữu hạn, không âm được chuẩn hóa trên các điểm hợp lệ thuộc view đã bật; ít nhất một trọng số khả dụng phải lớn hơn 0. |
| Maximum Similarity | Cosine lớn nhất trong các cặp được phép. Tùy chọn thử nghiệm nhằm tăng độ bao phủ (recall): một bối cảnh hoặc vùng cục bộ giống nhau có thể chi phối điểm số. |
| Balanced Multi-scale | `0.50 × Global + 0.30 × mean(available Full/Full, Upper/Upper, Lower/Lower) + 0.20 × best permitted non-Global pair`. Bỏ các thành phần không khả dụng và chuẩn hóa lại trọng số của các thành phần còn lại. Trọng số view tùy chỉnh chỉ áp dụng cho Weighted Average. |

So sánh chéo vùng (Cross-view) cho phép **Full↔Upper** và **Full↔Lower**, theo cả hai chiều ảnh mẫu/ứng viên. Không so sánh Global với các vùng cục bộ, hoặc Upper với Lower. Cross-view ảnh hưởng đến xếp hạng Maximum và Balanced; Weighted và Global Only chỉ hiển thị điểm cross-view để chẩn đoán. Các ảnh có điểm cuối cùng bằng nhau được sắp xếp theo đường dẫn đầy đủ. Ngưỡng được áp dụng cho điểm cuối cùng, sau đó mới áp dụng Top-K. Điểm vẫn nằm trong `[-1,1]`; không phải xác suất cùng danh tính. View bị thiếu/không hợp lệ được báo cáo rõ ràng, không điền thay bằng 0 hoặc 1. Điểm không đầy đủ có cờ **degraded** (suy giảm) và không tương đương với điểm có đầy đủ các view.

**Chuẩn bị và cache.** Nhấn **Tìm ảnh** để tạo các view còn thiếu khi cần, hoặc **Phân tích trước các vùng ảnh** để chuẩn bị các view đã bật cho bộ sưu tập hiện tại mà không cần ảnh mẫu. Tiến độ phân biệt các bước đọc cache, suy luận view còn thiếu, tính điểm và sắp xếp. Cơ chế bảo vệ thao tác dùng chung ngăn các thao tác quét, tìm kiếm và dọn dẹp xung đột. Thay đổi thiết lập sẽ đánh dấu kết quả cũ là đang chờ cập nhật cho đến lần tìm kiếm tiếp theo.

Cơ sở dữ liệu/schema SQLite hiện có được tái sử dụng mà không cần migration làm mất dữ liệu. Các bản ghi Global giữ nguyên chính xác khóa cũ. Các khóa mới mở rộng khóa đó với loại CLS, mã định danh view và `rgb-letterbox-124-116-104-catmullrom-crop65ceil-v1`; khóa cơ sở đã bao gồm SHA-256 của mô hình. Cache được tra cứu độc lập theo từng view và sử dụng khóa dựa trên nội dung ảnh. Tệp đổi tên vẫn tái sử dụng vector sau khi lập chỉ mục lại. Vector bị hỏng được xem là cache miss và được tạo lại. Thay đổi trọng số, ngưỡng hoặc Top-K không làm mất hiệu lực embedding. Bật một view chưa từng được tính có thể yêu cầu suy luận.

Một phiên ONNX được khởi tạo khi cần và dùng chung cho tất cả view còn thiếu trong một thao tác. Ảnh có cache miss được giải mã một lần vào RAM; không cần tạo ảnh tạm hoặc chỉnh sửa ảnh nguồn. Các view có đầu vào sau tiền xử lý giống hệt nhau dùng chung lần suy luận và vector trong RAM. SQLite lưu các bản ghi view có thể truy cập độc lập. Cache RAM có giới hạn tối đa 520 hash nội dung (500 ảnh cộng tối đa 20 ảnh mẫu); cache này cũng tái sử dụng vector giữa các lần tìm kiếm. Cache hit Global và vùng cục bộ, RAM hit, số lần suy luận mới và số lần tái sử dụng view giống hệt được báo cáo riêng; hit đếm số yêu cầu view, không phải số tệp duy nhất. Thống kê tìm kiếm bao gồm ảnh mẫu và các ứng viên đủ điều kiện.

Bốn vector Float32 cần **6,144 byte dữ liệu thô/ảnh**, so với 1,536 byte khi chỉ dùng Global: tăng tối đa 4,608 byte/ảnh, chưa tính overhead của SQLite. Một ảnh chưa có cache ở cả bốn view có thể cần bốn lần suy luận tuần tự (thêm ba lần nếu Global đã được cache). Không sử dụng suy luận song song không giới hạn hay chỉ mục gần đúng. Tìm kiếm khi đã có cache vẫn xác thực tệp/nội dung và checksum mô hình; tổng thời gian bao gồm các thao tác I/O này. Thời gian xử lý đặc trưng bao gồm xác thực ứng viên và trích xuất; thời gian tính điểm/sắp xếp được đo riêng. Bản build debug chậm hơn đáng kể. Membership đã được lưu trong SQLite; snapshot tìm kiếm tạo trong RAM và giới hạn an toàn 500 ảnh không thay đổi.

**Ví dụ:** bắt đầu với Weighted Average và tất cả view, chuẩn bị bộ sưu tập, sau đó tìm kiếm bằng một ảnh chân dung đã cắt. So sánh cùng ảnh mẫu bằng Standard và Balanced; kiểm tra những vùng nào tạo ra điểm cao. Hiệu chỉnh ngưỡng trên các ảnh đã gán nhãn thay vì giả định ngưỡng Global trước đây có cùng ý nghĩa với điểm tổng hợp. Multi-scale không đảm bảo nhận dạng nhân vật hoặc loại bỏ các kết quả dương tính giả do bối cảnh/trang phục.

Phiên bản hiện tại đã bao gồm **Multi-scale Embedding, Multi-scale Retrieval, Cross-view Matching, Combined Similarity Scoring và Multi-reference Retrieval** (trích xuất đặc trưng đa vùng, tìm kiếm đa vùng, so khớp chéo vùng, tính điểm tương đồng kết hợp và tìm bằng nhiều ảnh mẫu). YuNet + SFace đã có luồng riêng trên CLI/desktop để phát hiện, so sánh và nhóm khuôn mặt trong thư mục. Gán danh tính từ mẫu có nhãn, feedback/Rocchio, patch matching và HNSW chưa được triển khai. Xem [hướng dẫn đánh giá và kết quả kiểm chứng thực tế](../archive/RETRIEVAL_RESULTS.md#multi-scale-evaluation) để biết các bài kiểm thử, chỉ số trên dữ liệu đã gán nhãn và các tình huống dữ liệu còn cần đánh giá.
