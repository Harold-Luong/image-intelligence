# Image Intelligence — Luồng hoạt động, tính năng và thuật toán

Ngày cập nhật: **08/12/2026**. Luồng DINOv2 dựa trên commit **`49812a5`**; phần YuNet + SFace đối chiếu mã nguồn CLI và desktop hiện có trong working tree.

Tài liệu mô tả những gì đã triển khai trong dự án. Các ngưỡng và trọng số dưới đây là cấu hình hiện tại, chưa phải kết luận về độ chính xác trên mọi bộ ảnh.

## 1. Dự án hiện làm được gì?

Ứng dụng desktop xử lý ảnh trên máy tính: tìm ảnh giống mẫu, nhóm ảnh giống nhau, tìm bản trùng và so sánh hai ảnh. Luồng desktop hiện hướng tới Windows.

Đã tích hợp **YuNet + SFace trên CLI và desktop** để phát hiện, căn chỉnh, trích xuất đặc trưng và so sánh khuôn mặt. Desktop có thể quét cả thư mục và nhóm các ảnh có mặt tương đồng; chưa có kho mẫu gán nhãn hoặc tự xác nhận danh tính người/nhân vật. Xem [hướng dẫn nhóm khuôn mặt](FACE_FOLDER_GROUPING.vi.md).

| Tính năng đã có | Người dùng thao tác | Kết quả / kỹ thuật chính |
| --- | --- | --- |
| Thư mục ảnh dùng chung | Chọn và quét thư mục một lần trong phiên làm việc | Danh sách ảnh và dữ liệu AI dùng chung cho tìm ảnh, nhóm ảnh, kiểm tra ảnh trùng |
| Tìm bằng một ảnh mẫu | Chọn ảnh mẫu, điều chỉnh mức lọc, nhấn Tìm ảnh | Xếp hạng bằng độ tương đồng cosine |
| Tìm bằng nhiều ảnh mẫu | Chọn hoặc kéo thả tối đa 20 ảnh mẫu | Kết hợp điểm theo MAX, AVERAGE, CENTROID hoặc HYBRID |
| So sánh thêm các vùng ảnh | Bật trong Tùy chọn nâng cao | So sánh vùng giữa, toàn ảnh, phần trên và phần dưới |
| Nhóm ảnh giống nhau | Chọn mức độ giống rồi nhấn Nhóm ảnh | Mỗi ảnh trong nhóm phải đạt ngưỡng với mọi ảnh còn lại |
| Kiểm tra ảnh trùng | Nhấn Kiểm tra ảnh trùng trên thư mục dùng chung | Phát hiện bản sao y hệt và các phiên bản của cùng ảnh |
| Đề xuất bản nên giữ | Xem đề xuất, có thể đổi ảnh giữ lại | Đánh giá độ nét, độ phân giải và thông tin nén JPEG |
| Dọn bản trùng | Xem danh sách, xác nhận chuyển vào Thùng rác | Kiểm tra lại tệp trước khi chuyển; tự cập nhật nguồn ảnh sau thao tác |
| So sánh hai ảnh | Chọn trực tiếp ảnh A và ảnh B | Tính điểm cosine; hoạt động độc lập với thư mục dùng chung |
| Xem ảnh và chi tiết | Mở ảnh lớn, xem điểm và vùng so sánh | Giải thích kết quả, dùng kết quả làm ảnh mẫu mới |
| Theo dõi và hủy tìm kiếm | Xem tiến độ, nhấn Hủy tìm kiếm | Hủy có phối hợp; giữ dữ liệu phân tích đã lưu |
| CLI xuất CSV | Chạy công cụ `scan` | Xuất điểm từng cặp ảnh và danh sách nhóm |
| CLI phát hiện khuôn mặt | Chạy `face_cli inspect`, `detect` hoặc `detect-multiscale` | Kiểm tra đầu ra YuNet, phát hiện khung và 5 điểm mốc, lưu ảnh đánh dấu |
| Khuôn mặt trên desktop | Phát hiện, so sánh hoặc quét thư mục | Căn chỉnh và so sánh SFace; nhóm ảnh theo mặt, xem ảnh nguồn, loại/khôi phục và nhóm lại theo ngưỡng |
| Tìm nhân vật bằng ảnh mẫu | Chọn ảnh mẫu và thư viện; có thể chọn riêng một/vài mặt | So sánh tất cả mặt thư viện với các mặt mẫu; không chọn mặt thì dùng tất cả, trả ảnh có ít nhất một mặt phù hợp và xếp theo điểm cao nhất |
| Công cụ kiểm thử / đánh giá | Chạy test, script và example | Kiểm tra thứ hạng, cache, nhiều mẫu, nhiều vùng và dọn ảnh |

## 2. Flow sử dụng tổng thể

```mermaid
flowchart TD
    A["Mở ứng dụng"] --> B["Chọn và quét thư mục ảnh dùng chung"]
    B --> C["Tìm tệp ảnh và chuẩn bị dữ liệu phân tích"]
    C --> D["Thư mục sẵn sàng trong phiên làm việc"]
    D --> E["Tìm ảnh giống mẫu"]
    D --> F["Nhóm ảnh giống nhau"]
    D --> G["Kiểm tra ảnh trùng"]
    E --> H["Chọn 1–20 ảnh mẫu và tìm"]
    F --> I["Nhóm từ dữ liệu đã phân tích"]
    G --> J["Kiểm tra nội dung và chất lượng tệp"]
    J --> K["Chọn bản giữ lại, xác nhận dọn"]
    K --> L["Chuyển bản trùng vào Thùng rác"]
    L --> M["Tự cập nhật thư mục dùng chung"]
    M --> D
    A --> N["Chọn riêng ảnh A và B"]
    N --> O["So sánh hai ảnh"]
```

**“Quét một lần”** nghĩa là chọn nguồn và duyệt danh sách ảnh một lần để các chức năng cùng sử dụng. Mỗi chức năng vẫn thực hiện phần việc riêng: tính thứ hạng, phân nhóm hoặc đọc nội dung để xác định bản trùng. Bật thêm vùng so sánh có thể cần phân tích thêm các vùng chưa có dữ liệu.

| Tình huống | Hành vi hiện tại |
| --- | --- |
| Chuyển giữa ba trang dùng chung thư mục | Giữ nguồn và kết quả của từng trang; không tự quét lại |
| Đổi thư mục | Xóa kết quả cũ, vô hiệu hóa phiên dọn ảnh trùng cũ và chuẩn bị nguồn mới |
| Hủy hộp thoại chọn thư mục | Giữ nguồn hiện tại |
| Thêm, xóa, đổi tên hoặc sửa ảnh bên ngoài ứng dụng | Người dùng nhấn Cập nhật thư mục |
| Dọn ảnh trùng, kể cả có lỗi một phần | Xóa kết quả cũ và tự thử cập nhật lại nguồn chung; lỗi được thông báo |
| Quét thất bại | Chưa có nguồn sẵn sàng; cho phép quét lại hoặc chọn thư mục khác |
| Đóng rồi mở lại ứng dụng | Quét lại để dựng danh sách trong RAM; tái sử dụng dữ liệu AI đã lưu trong SQLite |

Mã điều phối: [App.vue](../desktop/src/App.vue), [retrieval_commands.rs](../desktop/src-tauri/src/retrieval_commands.rs), [duplicate_commands.rs](../desktop/src-tauri/src/duplicate_commands.rs).

## 3. Quét thư mục và trích xuất đặc trưng

```mermaid
flowchart TD
    A["Thư mục được chọn"] --> B["Duyệt thư mục con, lập danh sách ảnh"]
    B --> C["Kiểm tra giới hạn 500 ảnh"]
    C --> D["Đọc thông tin tệp và SHA-256"]
    D --> E{"Có vector hợp lệ trong cache?"}
    E -->|Có| F["Dùng lại vector"]
    E -->|Không| G["Tiền xử lý ảnh"]
    G --> H["DINOv2-Small qua ONNX Runtime"]
    H --> I["Lấy CLS token 384 chiều, chuẩn hóa L2"]
    I --> J["Lưu vector vào SQLite"]
    F --> K["ScanSnapshot trong RAM"]
    J --> K
    K --> L["Dùng chung cho các chức năng"]
```

### Dữ liệu đầu vào và mô hình

- Luồng desktop duyệt JPG/JPEG, PNG, WebP, BMP, TIF/TIFF, gồm thư mục con; tối đa 500 tệp ảnh được phát hiện.
- Mô hình trong luồng quét/tìm ảnh tương đồng: **DINOv2-Small**, chạy bằng **ONNX Runtime** thông qua crate Rust `ort`. Luồng khuôn mặt riêng dùng YuNet + SFace trên CLI và desktop, mô tả ở mục 8.
- Ảnh cơ bản được đổi sang RGB, resize sao cho cạnh ngắn bằng 256 pixel, rồi cắt giữa 224 × 224 pixel bằng bộ lọc CatmullRom.
- Giá trị RGB được chuẩn hóa theo mean `[0.485, 0.456, 0.406]`, std `[0.229, 0.224, 0.225]`; tensor có dạng `[1, 3, 224, 224]`.
- Lấy CLS token 384 chiều từ `last_hidden_state`, sau đó chuẩn hóa L2. Vector này biểu diễn đặc trưng thị giác để so sánh.
- Chỉ nạp mô hình trong luồng quét khi cần tính vector mới. Tệp mô hình vẫn phải tồn tại để kiểm tra checksum của cache.

**Lưu ý:** `Global` trong mã là cách cắt vùng giữa nói trên. `FullImage` ở chế độ nhiều vùng giữ toàn bộ ảnh bằng resize và thêm viền; hai cách này khác nhau.

### Cache và dữ liệu dùng chung

| Nơi lưu | Nội dung | Vòng đời |
| --- | --- | --- |
| SQLite `embeddings.db` | Vector theo SHA-256 nội dung ảnh + checksum mô hình + phiên bản xử lý; vùng ảnh có khóa riêng | Giữ qua các lần mở ứng dụng |
| `ScanSnapshot` trong RAM | Danh sách tệp đã phát hiện, vector hợp lệ, hash, thông tin tệp, thư mục và thống kê | Thay thế khi quét/cập nhật nguồn; mất khi thoát |
| `FeatureMemory` trong RAM | Dữ liệu đặc trưng phục vụ tìm kiếm nhiều vùng/nhiều mẫu | Trong phiên chạy |
| `DuplicateSnapshot` trong RAM | Báo cáo bản trùng, thư mục gốc và danh sách tệp được phép dọn | Bị vô hiệu hóa khi thay nguồn; không lưu lâu dài |

Danh sách tệp đã phát hiện được giữ cả khi một số ảnh trích xuất AI thất bại. Kiểm tra ảnh trùng có thể xét các tệp đó, còn tìm ảnh và phân nhóm dùng những ảnh có vector hợp lệ. Nếu không có ảnh nào phân tích thành công, bước chuẩn bị nguồn hiện báo lỗi.

Mã nguồn: [folder_scan.rs](../src/folder_scan.rs), [preprocess.rs](../src/preprocess.rs), [model.rs](../src/model.rs), [embedding_cache.rs](../src/embedding_cache.rs).

## 4. Tìm ảnh bằng một hoặc nhiều ảnh mẫu

```mermaid
flowchart TD
    A["Chọn 1–20 ảnh mẫu"] --> B["Kiểm tra ảnh, loại mẫu không hợp lệ hoặc trùng nội dung"]
    B --> C["Lấy vector mẫu từ cache hoặc tính mới"]
    C --> D["Duyệt các ảnh hợp lệ của thư mục chung"]
    D --> E["Áp dụng tùy chọn ẩn ảnh mẫu và bản sao"]
    E --> F["So sánh từng ảnh với từng mẫu"]
    F --> G{"Có nhiều mẫu hợp lệ?"}
    G -->|Một mẫu| H["Dùng điểm so sánh với mẫu đó"]
    G -->|Nhiều mẫu| I["Kết hợp bằng MAX / AVERAGE / CENTROID / HYBRID"]
    H --> J["Lọc theo điểm cuối"]
    I --> J
    J --> K["Xếp điểm giảm dần, giới hạn số kết quả"]
    K --> L["Hiển thị ảnh, thứ hạng và chi tiết"]
```

### Điểm cosine và cách xếp hạng

Vector đã chuẩn hóa L2 nên cosine được tính bằng tích vô hướng:

```text
cosine(a, b) = tổng(a[i] × b[i]), i = 0..383
```

Điểm dùng khi xếp hạng được giới hạn trong `[-1, 1]`. Điểm cao hơn nghĩa là đặc trưng thị giác gần nhau hơn. **0,85 không có nghĩa là giống 85%** hoặc có xác suất 85% cùng người/cùng vật.

Tìm kiếm hiện là **so sánh chính xác với toàn bộ ứng viên hợp lệ**; chưa dùng HNSW hay tìm kiếm gần đúng. Nếu điểm bằng nhau, đường dẫn được dùng để giữ thứ tự ổn định. Chỉ áp dụng giới hạn số ảnh sau khi lọc và xếp hạng. Kết quả không bị giới hạn bởi nhóm ảnh đã tạo ở trang phân nhóm.

### Kết hợp nhiều ảnh mẫu

Với một ảnh ứng viên `x`, gọi `s1…sm` là điểm so với từng mẫu hợp lệ:

| Chế độ | Cách tính | Hành vi |
| --- | --- | --- |
| MAX | `max(s1…sm)` | Ưu tiên ảnh giống một mẫu nhất; mẫu ít giống không kéo điểm xuống |
| AVERAGE | `sum(s1…sm) / m` | Xét điểm giống trung bình với các mẫu |
| CENTROID | Cosine với vector trung bình của các mẫu sau khi chuẩn hóa L2 | So sánh với đặc điểm tổng hợp của các mẫu |
| HYBRID — mặc định | `0,50 × MAX + 0,30 × AVERAGE + 0,20 × CENTROID` | Max có trọng số lớn nhất, các thành phần còn lại vẫn ảnh hưởng thứ hạng |

Trong HYBRID, các tỷ lệ là **trọng số đóng góp vào điểm**, không phải phần trăm giống nhau. Có thể chỉnh trọng số trong phần nâng cao; ứng dụng tự chuẩn hóa tổng trọng số.

Ví dụ: điểm với ba mẫu là `0,92 / 0,65 / 0,71`, điểm centroid là `0,81`:

```text
MAX      = 0,92
AVERAGE  = 0,76
HYBRID   = 0,50 × 0,92 + 0,30 × 0,76 + 0,20 × 0,81 = 0,85
```

- Ngưỡng lọc áp dụng lên **điểm cuối** của chế độ đang chọn.
- Các ảnh mẫu trùng SHA-256 chỉ đóng góp một lần. Mẫu lỗi được báo và bỏ qua; nếu không còn mẫu hợp lệ thì tìm kiếm thất bại.
- Chỉ còn một mẫu hợp lệ thì dùng luồng một mẫu, không áp dụng trọng số kết hợp nhiều mẫu.
- Centroid được tính từ vector **Global** của các mẫu, kể cả khi bật nhiều vùng.
- Nếu centroid gần vector không: HYBRID bỏ thành phần này và chuẩn hóa lại các trọng số còn lại; CENTROID báo không khả dụng.

### Mặc định và thao tác giao diện

| Thiết lập | Giá trị hiện tại |
| --- | --- |
| Phạm vi so sánh | Cơ bản, dùng vùng giữa ảnh |
| Kết hợp nhiều mẫu | HYBRID, tỷ lệ 50/30/20 |
| Điểm tối thiểu | 0,70 |
| Số ảnh hiển thị tối đa | 100 |
| Ẩn chính ảnh mẫu | Bật |
| Ẩn bản sao y hệt ảnh mẫu | Tắt |

Giao diện chính dùng thanh **Tìm rộng hơn → Lọc kỹ hơn**. Điểm cụ thể, chế độ lọc và phương pháp so sánh nằm trong **Tùy chọn nâng cao**. Đổi thiết lập cần nhấn Tìm ảnh để áp dụng. Khi không có kết quả, có nút tìm lại không giới hạn điểm.

Mã nguồn: [ImageRetrieval.vue](../desktop/src/components/ImageRetrieval.vue), [image_retrieval.rs](../src/image_retrieval.rs), [multireference_retrieval.rs](../src/multireference_retrieval.rs), [reference_fusion.rs](../src/reference_fusion.rs).

## 5. Tìm kiếm nhiều vùng ảnh — Multi-scale

Đây là lựa chọn nâng cao, mặc định chưa bật. Vẫn dùng cùng mô hình DINOv2-Small.

| Vùng | Cách lấy ảnh đầu vào |
| --- | --- |
| Global / Vùng giữa ảnh | Resize cạnh ngắn 256, cắt giữa 224 × 224 |
| FullImage / Toàn ảnh | Giữ toàn bộ ảnh, resize vừa khung 224 × 224 và thêm viền |
| UpperRegion / Vùng trên | Lấy 65% chiều cao phía trên, resize và thêm viền |
| LowerRegion / Vùng dưới | Lấy 65% chiều cao phía dưới, resize và thêm viền |

Vùng trên và dưới chồng lấn nhau. Viền dùng màu RGB `[124, 116, 104]`. Global luôn có trong cấu hình vùng.

| Cách tính điểm giữa một mẫu và một ứng viên | Quy tắc |
| --- | --- |
| Global Only | Chỉ dùng điểm Global |
| Weighted Average — mặc định khi bật nhiều vùng | Trung bình các điểm cùng vùng; tỷ trọng Giữa/Toàn/Trên/Dưới là `0,30 / 0,30 / 0,25 / 0,15` |
| Maximum Similarity | Lấy điểm cao nhất trong các cặp vùng được phép so sánh |
| Balanced | Khi đủ thành phần: `50% Global + 30% trung bình điểm cùng vùng ngoài Global + 20% cặp tốt nhất ngoài Global` |

Cross-view cho phép so sánh Toàn ảnh với vùng Trên/Dưới theo hai chiều. Trong Weighted Average, điểm khác vùng chỉ dùng cho chi tiết đối chiếu; Maximum và Balanced có thể dùng để tính điểm. Khi thiếu dữ liệu vùng, trả thông tin thiếu và chuẩn hóa lại các thành phần khả dụng khi chiến lược cho phép.

**Có hai bước kết hợp riêng:** tính điểm vùng cho từng cặp mẫu–ứng viên trước, sau đó mới dùng MAX/AVERAGE/CENTROID/HYBRID giữa các mẫu. `Maximum Similarity` của nhiều vùng không phải cùng một thiết lập với `MAX` của nhiều mẫu.

Dữ liệu vùng được cache riêng, tạo khi tìm hoặc qua nút Phân tích trước các vùng ảnh. Đổi trọng số không làm mất các vector hợp lệ đã lưu.

Mã nguồn: [multiscale.rs](../src/multiscale.rs), [multiscale_similarity.rs](../src/multiscale_similarity.rs), [multiscale_retrieval.rs](../src/multiscale_retrieval.rs).

## 6. Nhóm ảnh giống nhau

Thuật toán hiện tại là **phân nhóm tham lam với điều kiện mọi cặp đạt ngưỡng**, không dùng K-means hay DBSCAN.

1. Duyệt ảnh theo thứ tự đường dẫn đã sắp xếp.
2. Với mỗi nhóm hiện có, tính điểm nhỏ nhất giữa ảnh mới và các thành viên của nhóm.
3. Nhóm chỉ hợp lệ nếu điểm nhỏ nhất đó lớn hơn hoặc bằng ngưỡng.
4. Nếu nhiều nhóm hợp lệ, chọn nhóm có điểm nhỏ nhất cao nhất; nếu không có, tạo nhóm mới.
5. Trả ảnh đại diện, điểm trung bình/thấp nhất; ma trận điểm từng cặp dành cho nhóm tối đa 30 ảnh.

Ví dụ: A giống B, B giống C nhưng A không đủ giống C thì cả ba không được ghép vào cùng nhóm chỉ nhờ B.

Ngưỡng mặc định trên trang nhóm là **0,80**, khác ngưỡng tìm ảnh **0,70**. Đổi ngưỡng rồi nhóm lại dùng vector trong RAM; không duyệt lại thư mục hoặc chạy lại AI. Nhóm chỉ phục vụ hiển thị, không tự di chuyển các tệp thành thư mục mới. Kết quả phụ thuộc thứ tự duyệt của thuật toán tham lam.

Mã nguồn: [folder_scan.rs](../src/folder_scan.rs), [scan_commands.rs](../desktop/src-tauri/src/scan_commands.rs), [FolderScanner.vue](../desktop/src/components/FolderScanner.vue).

## 7. Phát hiện bản trùng, chọn bản giữ và dọn ảnh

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

Mã nguồn: [duplicates.rs](../src/duplicates.rs), [duplicates/visual.rs](../src/duplicates/visual.rs), [duplicate_commands.rs](../desktop/src-tauri/src/duplicate_commands.rs).

## 8. Kiến trúc và các kỹ thuật hỗ trợ

| Thành phần | Công nghệ / kỹ thuật | Vai trò |
| --- | --- | --- |
| Giao diện | Vue 3, TypeScript, Vite | Nguồn ảnh chung, các trang chức năng, trạng thái và xem trước |
| Ứng dụng desktop | Tauri 2 | Hộp thoại tệp, gọi Rust qua IPC, phục vụ ảnh cục bộ |
| Engine | Rust | Đọc ảnh, tiền xử lý, tính điểm, phân nhóm và kiểm tra bản trùng |
| AI | DINOv2-Small, ONNX Runtime | Tạo vector 384 chiều từ ảnh hoặc vùng ảnh |
| Khuôn mặt trên CLI và desktop | YuNet + SFace, ONNX Runtime | Phát hiện, căn chỉnh, đặc trưng 128 chiều, so sánh và nhóm ảnh theo mặt |
| Lưu dữ liệu AI | SQLite, `rusqlite`, WAL | Cache bền vững theo nội dung và phiên bản mô hình |
| Nhận diện nội dung tệp | SHA-256 | Khóa cache, bản sao y hệt và kiểm tra trước thao tác |
| Chạy việc nặng | `spawn_blocking` | Đưa xử lý ảnh ra worker thay vì chặn luồng giao diện |
| Trạng thái dùng chung | `Arc`, `Mutex`, `ScanState` | Chia sẻ snapshot giữa các lệnh Rust |
| Chống thao tác xung đột | `OperationState`, guard RAII, atomic flag | Chỉ cho một thao tác xử lý tệp chính chạy tại một thời điểm |
| Báo tiến độ | Tauri `Channel` | Chuyển tiến độ xử lý về giao diện |
| Hủy tìm kiếm | Request ID và `AtomicBool` | Hủy đúng lượt tìm tại các điểm kiểm tra; dữ liệu đã cache được giữ |
| Kiểm tra tệp thay đổi | Metadata và hash tùy luồng | Báo hoặc bỏ qua tệp mất/thay đổi thay vì dùng kết quả không còn phù hợp |

Hủy tìm kiếm không nhất thiết dừng tức thì giữa một lệnh đọc tệp hay suy luận; ứng dụng đợi tới điểm kiểm tra tiếp theo. Không phải mọi nút xử lý đều có chức năng hủy.

**So sánh hai ảnh:** lệnh hiện tại nạp mô hình, tạo vector A và B rồi tính cosine; chưa dùng cache SQLite hay snapshot thư mục chung cho luồng này.

**CLI:** `cargo run --bin scan -- <directory> [threshold]` xuất `output/similarity.csv` và `output/groups.csv`. CLI có luồng quét riêng, chưa dùng cơ chế cache/thư mục chung của desktop; danh sách định dạng CLI hiện gồm JPG/JPEG, PNG, WebP, BMP.

Mã nguồn: [commands.rs](../desktop/src-tauri/src/commands.rs), [operation_state.rs](../desktop/src-tauri/src/operation_state.rs), [search_control.rs](../src/search_control.rs), [bin/scan.rs](../src/bin/scan.rs).

### 8.1. Phát hiện khuôn mặt bằng YuNet — CLI

Engine được export từ `src/lib.rs` và dùng chung cho [face_cli.rs](../src/bin/face_cli.rs) và [các lệnh Tauri](../desktop/src-tauri/src/face_commands.rs). Các module chính nằm trong [face_engine/mod.rs](../src/face_engine/mod.rs); [folder.rs](../src/face_engine/folder.rs) xử lý quét và nhóm thư mục.

Chạy từ thư mục gốc dự án. Mô hình phải có tại **`models/face_detection_yunet_2026may.onnx`**, theo hằng `MODEL_PATH`; chưa có tham số CLI để đổi mô hình. Luồng này không cần mô hình DINOv2.

```powershell
cargo run --release --bin face_cli -- inspect
cargo run --release --bin face_cli -- detect "C:/images/sample.jpg" 0.7 640 "faces-single.png"
cargo run --release --bin face_cli -- detect-multiscale "C:/images/sample.jpg" 0.5 1280 "faces-multiscale.png"
```

| Lệnh / tham số | Hành vi hiện tại |
| --- | --- |
| `inspect` | Chạy tensor toàn số 0 `[1, 3, 320, 320]`, in shape/số phần tử của `cls`, `obj`, `bbox`, `kps` ở stride 8/16/32; không đọc ảnh thật |
| `detect <image> [threshold] [max_side] [output]` | Phát hiện một kích thước; mặc định threshold `0.7`, max_side `640` |
| `detect-multiscale <image> [threshold] [max_side] [output]` | Phát hiện nhiều kích thước; mặc định threshold `0.5`, max_side `1280` |
| `threshold` | Giá trị hữu hạn trong `[0, 1]`, lọc điểm phát hiện khuôn mặt |
| `max_side` | Số nguyên trong `[32, 4096]`, giới hạn cạnh dài khi resize, trước khi thêm vùng đệm |
| `output` | Mặc định `face-detected.png`; từ chối đường dẫn đã tồn tại, thư mục cha phải có sẵn |

Tham số theo vị trí: muốn chỉ định `output` phải truyền cả `threshold` và `max_side`. CLI in số khuôn mặt, thời gian, confidence, bounding box `[x, y, width, height]` và 5 điểm mốc theo tọa độ pixel ảnh gốc. Ảnh lưu có khung xanh lá và điểm mốc đỏ; trường hợp không có khuôn mặt vẫn lưu ảnh.

```mermaid
flowchart TD
    A["Ảnh đầu vào"] --> B["Đọc RGB, resize giữ tỷ lệ và không phóng to"]
    B --> C["Pad lên bội số 32; BGR, CHW, float32"]
    C --> D["YuNet qua ONNX Runtime"]
    D --> E["Giải mã cls / obj / bbox / kps ở stride 8, 16, 32"]
    E --> F["Lọc confidence, đổi tọa độ về ảnh gốc"]
    F --> G["Sắp điểm giảm dần và NMS"]
    G --> H["Nếu nhiều kích thước: gộp và NMS toàn cục"]
    H --> I["In kết quả; vẽ khung và điểm mốc; lưu ảnh"]
```

Tiền xử lý dùng bộ lọc Triangle, đổi RGB sang BGR và bố trí tensor `[1, 3, H, W]`; giữ giá trị pixel ở thang 0–255 dạng `f32`, không dùng chuẩn hóa ImageNet của DINOv2. Confidence được tính bằng `sqrt(clamp(cls, 0, 1) × clamp(obj, 0, 1))`. Mỗi lần phát hiện giữ tối đa 5.000 ứng viên có điểm cao nhất trước khi áp dụng NMS (Non-Maximum Suppression); loại khung có IoU lớn hơn `0.3` với khung đã chọn.

Chế độ nhiều kích thước lấy các mức trong `[320, 640, 1280]` không vượt `max_side`, thêm chính `max_side`, rồi bỏ mức trùng. Engine giới hạn theo kích thước ảnh gốc để tránh suy luận lặp ở cùng độ phân giải; gộp kết quả và chạy NMS toàn cục với cùng ngưỡng IoU `0.3`. **Multi-scale YuNet thay đổi độ phân giải đầu vào**, còn multi-scale DINOv2 ở mục 5 lấy các vùng ảnh khác nhau.

Confidence không phải điểm cùng danh tính. `Face #1`, `Face #2` chỉ đánh số kết quả trong lượt chạy, không phải ID ổn định của người/nhân vật. CLI còn hỗ trợ `align`, `embed` và `compare`; chưa có tracking hoặc kho danh tính. Desktop giữ snapshot khuôn mặt riêng trong phiên nhưng đã lưu candidate/kết quả YuNet và vector SFace trong các bảng riêng của `embeddings.db`, cùng file database với DINOv2. Xem [cache và quét mặt tăng dần](FACE_CACHE.vi.md), lệnh mới `scan-faces` và [handoff](CACHE_HANDOFF.vi.md).

### 8.2. YuNet + SFace: so sánh và nhóm khuôn mặt

Luồng hiện tại phân biệt so sánh đặc trưng với gán danh tính:

| Bước | Vai trò | Trạng thái |
| --- | --- | --- |
| YuNet | Phát hiện khuôn mặt, bounding box và 5 điểm mốc | Đã có trên CLI và desktop |
| Căn chỉnh khuôn mặt | Dùng điểm mốc để chuẩn bị ảnh đầu vào SFace | Đã có, kích thước 112 × 112 |
| SFace | Trích xuất embedding khuôn mặt để phục vụ so khớp | Đã có, 128 chiều chuẩn hóa L2 |
| Kho mẫu danh tính | Lưu mẫu khuôn mặt và nhãn người/nhân vật để đối chiếu | Chưa triển khai |
| So sánh và nhóm | So sánh cosine và áp dụng ngưỡng | Đã có so sánh CLI/desktop và nhóm cả thư mục; ngưỡng còn cần hiệu chỉnh theo dữ liệu |
| Tích hợp sản phẩm | Hiển thị kết quả trên desktop | Đã có phát hiện, so sánh, thư viện trong phiên và nhóm theo thư mục |

Quét thư mục xử lý từng mặt, nhóm khi mọi cặp trong nhóm đạt ngưỡng để tránh gộp dây chuyền. Có thể đổi ngưỡng hoặc loại/khôi phục mặt rồi nhóm lại từ điểm đã lưu trong RAM. Xem [cách dùng, thuật toán và giới hạn](FACE_FOLDER_GROUPING.vi.md).

Tab **Tìm nhân vật** dùng thư viện mặt riêng để tìm bằng ảnh mẫu. Đổi mặt mẫu hoặc mức giống nhau không cần quét lại thư viện; kết quả không bị giới hạn bởi nhóm. Không chọn riêng mặt nào sẽ tìm ảnh chứa bất kỳ nhân vật hợp lệ nào trong mẫu. Xem [luồng tìm nhân vật](FACE_SEARCH.vi.md).

Mục tiêu tiếp theo là nhận dạng danh tính người/nhân vật từ khuôn mặt. Cần đánh giá riêng khả năng phát hiện và khả năng phân biệt danh tính trên tập ảnh mục tiêu, đặc biệt nếu có nhân vật minh họa/anime; chưa có kết quả để khẳng định YuNet + SFace đáp ứng các trường hợp đó. Không dùng ngưỡng phát hiện YuNet hoặc ngưỡng cosine DINOv2 làm ngưỡng danh tính mặc định cho SFace.

## 9. Kiểm thử và đánh giá đã có

| Nhóm kiểm tra | Phạm vi |
| --- | --- |
| Unit/integration ở engine | Cosine, thứ hạng, ngưỡng, số kết quả, cache, tệp thay đổi, phân nhóm, nhiều mẫu, nhiều vùng, bản trùng |
| Kiểm tra dùng chung nguồn | Cùng snapshot cho tìm/nhóm/trùng; không tự đưa tệp mới vào danh sách đã quét; từ chối tệp ngoài nguồn |
| Unit ở Tauri | Khóa thao tác, hủy theo request ID, từ chối phiên dọn cũ |
| Browser smoke nguồn chung | Quét một lần dùng ba trang, đổi/hủy chọn thư mục, quét lỗi/thử lại, tự cập nhật sau dọn, bố cục cửa sổ hẹp |
| Test mô hình thật, chạy riêng | Các bài trong `tests/` cần mô hình ONNX, dùng ảnh fixture sinh ra |
| Đánh giá retrieval | Precision@K, Recall@K, Average Precision và thống kê theo ngưỡng trên dữ liệu có nhãn |

Kết quả kiểm tra gần nhất cho thay đổi thư mục dùng chung: **73 test engine + 4 test Tauri đạt**, **1 test tích hợp Thùng rác được bỏ qua theo mặc định**. Build giao diện và browser smoke nguồn chung đã đạt. Browser smoke dùng Tauri giả lập, không thay thế kiểm tra native hoặc đánh giá độ chính xác trên ảnh thực tế.

Các lệnh kiểm tra:

```powershell
cargo test --lib
cargo test --manifest-path desktop/src-tauri/Cargo.toml --lib
cd desktop
npm.cmd run build
# Cần Vite đang chạy, Playwright cài bên ngoài và trình duyệt phù hợp.
# PLAYWRIGHT_MODULE có thể trỏ tới module Playwright bên ngoài dự án.
node scripts/smoke-shared-library.mjs
```

Tham khảo [kịch bản đánh giá retrieval](RETRIEVAL_EVALUATION.md), [smoke nguồn chung](../desktop/scripts/smoke-shared-library.mjs), [công thức chỉ số đánh giá](../src/retrieval_evaluation.rs).

**YuNet + SFace:** các benchmark DINOv2 ở trên không xác nhận độ chính xác khuôn mặt. Kiểm tra mới cho nhóm thư mục đạt **81 test engine**, build frontend/backend và chạy native UI/IPC/ONNX trên bộ thử 5 ảnh; xem [phạm vi kiểm chứng](FACE_FOLDER_GROUPING.vi.md#kiểm-chứng). Chưa có benchmark danh tính trên bộ ảnh đã gán nhãn.

## 10. Giới hạn và phần chưa triển khai

- Desktop giới hạn 500 ảnh; dữ liệu danh sách thư mục chưa được lưu thành chỉ mục bền vững qua lần khởi động.
- Chưa dùng HNSW/ANN, cơ sở dữ liệu vector chuyên dụng hay tìm kiếm ảnh bằng câu văn.
- Đã có phát hiện YuNet, so sánh SFace và nhóm khuôn mặt trên desktop; chưa có kho mẫu gán nhãn, tự xác nhận danh tính, phát hiện chủ thể tổng quát hoặc tự tách nền. Điểm DINOv2 cao có thể đến từ nền, màu, trang phục hay bố cục.
- Các ngưỡng mặc định và trọng số nhiều mẫu/nhiều vùng chưa được hiệu chỉnh cho mọi bộ ảnh thực tế.
- Chưa tự theo dõi thay đổi thư mục ngoài ứng dụng; người dùng cần nhấn Cập nhật thư mục.
- Cache giúp giảm suy luận nhưng không loại bỏ mọi lần đọc/hash tệp. So sánh hai ảnh và CLI hiện chưa tái sử dụng cache như luồng tìm kiếm desktop.
- Phân nhóm không tự tổ chức lại thư mục trên đĩa; xuất CSV hiện nằm ở CLI.
- Visual duplicate matching là quy tắc thận trọng; chỉnh sửa mạnh, crop, tăng nét, upscale hoặc nén có thể ảnh hưởng khả năng ghép và đề xuất bản giữ.
- Việc đóng gói/phân phối mô hình chưa thay đổi: các lệnh desktop hiện tham chiếu `models/dinov2-small.onnx` theo đường dẫn phát triển.

Khi phát triển tiếp, cập nhật các mục tương ứng trong tài liệu này cùng với thay đổi mã nguồn, đặc biệt là giá trị mặc định, cách kết hợp điểm và vòng đời của thư mục dùng chung.
