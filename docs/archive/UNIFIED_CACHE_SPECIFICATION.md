# Đặc tả và prompt tiếp tục: Unified AI Cache

> Tài liệu lịch sử từ đợt triển khai trước; không phải trạng thái hiện hành. Xem [implementation status](../development/IMPLEMENTATION_STATUS.md) và [roadmap](../development/ROADMAP.md). Các kết quả bên dưới chưa được chạy lại trong lần audit tài liệu.

Ngày: 08/12/2026. Tài liệu này thay thế yêu cầu Phase 1 ban đầu; trạng thái thực tế nằm trong `CACHE_HANDOFF.vi.md`.

## Mục tiêu sản phẩm

Quét thư viện một lần, tái sử dụng dữ liệu để tìm theo nhân vật, tìm theo nội dung và nhóm ảnh giống nhau. Giữ kết quả phân tích qua lần mở ứng dụng. Giữ ảnh gốc nguyên vẹn, xử lý offline trên CPU. Không thay đổi ngưỡng mặc định hoặc thuật toán tìm kiếm trong đợt cache.

## Prompt cho phiên triển khai tiếp theo

Đọc tài liệu này, `CACHE_HANDOFF.vi.md`, README và mã thực tế trước khi sửa. Kiểm tra git diff để không ghi đè công việc đang có. Tiếp tục mục chưa hoàn tất, cập nhật handoff bằng kết quả thực tế; không tuyên bố toàn bộ Phase 1 hoàn tất khi mới có cache. Không cần viết lại các engine, thêm mô hình, ANN, HNSW hay thuật toán nhóm mới. Không xóa/reset database người dùng. Không gửi ảnh, vector hoặc metadata ra mạng.

## Hợp đồng dữ liệu

- Tái sử dụng `embeddings.db` và bảng `embeddings` DINOv2. Thêm migration có phiên bản riêng, giao dịch ngắn, WAL, busy timeout; không giữ transaction khi inference.
- Tách vị trí file khỏi hash nội dung. Nhiều vị trí có thể cùng nội dung. File đổi A → B chỉ thay liên kết vị trí; không xóa kết quả A mà bản sao khác còn dùng.
- Fast scan dựa size + mtime; strict scan tính lại SHA-256. Fast scan không bảo đảm phát hiện thay đổi giữ nguyên cả hai thuộc tính.
- Kết quả phải được tính từ đúng byte đã hash. Kiểm tra thay đổi file trước/sau xử lý; không công bố kết quả cho file đã đổi giữa lượt.
- Trạng thái theo từng công đoạn: pending, complete, failed. Detection complete có 0 mặt khác với chưa chạy/lỗi. Retry chỉ xử lý phần thiếu/lỗi.
- Chuẩn hóa orientation trước phát hiện; version orientation/decode thuộc khóa cache. Không đổi quy tắc decode của DINOv2 mà vẫn giữ khóa cũ.

## Các khóa cache

| Dữ liệu | Khóa/điều kiện |
| --- | --- |
| DINOv2 | Giữ khóa hiện có: hash nội dung + model fingerprint + preprocess/view version |
| Candidate set | Hash nội dung + YuNet fingerprint + decode/preprocess version + kích thước resize/padding hiệu dụng |
| Candidate coverage | Base threshold, completeness, ordinal xác định; chỉ dùng khi đủ bao phủ yêu cầu |
| Processed detections | Candidate generation + threshold + local/global NMS + thứ tự scale + version giới hạn/sắp xếp |
| Aligned input | Hash ảnh + landmarks chính xác + alignment/orientation version |
| SFace | Aligned input key + SFace fingerprint + preprocessing/L2 version |
| Thumbnail | Hash ảnh + bbox + expansion/resize version |

Không dùng số thứ tự mặt làm khóa embedding. Không dùng tương đồng vị trí gần đúng để quyết định dùng lại vector. ID dùng trên UI có thể theo phiên, khóa inference phải ổn định. Exclusion người dùng tách khỏi dữ liệu inference, có phạm vi vị trí/ngữ cảnh rõ ràng.

## Candidate reconstruction

Lưu candidate trước local NMS và trước giới hạn 5.000. Giữ thứ tự khi confidence bằng nhau. Tái dựng theo đúng thứ tự: lọc threshold → stable sort confidence → truncate 5.000 từng scale → local NMS → ghép scale theo thứ tự xác định → global NMS. Single-scale không thêm global NMS.

Base mặc định 0.30; UI detection giữ 0.60, phạm vi 0.30–0.95. Candidate rỗng vẫn là hit hợp lệ. Scale mới chỉ chạy scale thiếu. Threshold thấp hơn coverage hoặc dữ liệu bị hỏng phải miss. Nếu vượt hạn mức lưu, trả kết quả trực tiếp đầy đủ, không ghi bản thiếu như complete. Đổi detection threshold có thể tạo mặt mới cần SFace; đổi recognition threshold không chạy mô hình. Desktop recognition giữ 0.50; CLI compare giữ 0.363.

## Artifact và vòng đời

Aligned 112×112, thumbnail 256×256 đều từ ảnh gốc. File cache có khóa version ổn định, ghi staging rồi rename; DB chỉ ghi complete sau file thành công. Artifact thiếu/hỏng được tạo lại. Embedding hợp lệ không phụ thuộc việc còn giữ file aligned. Session Drop/release không được xóa cache bền vững. Cleanup chỉ xóa bên trong cache root đã xác minh và sau kiểm tra tham chiếu; không chạm ảnh gốc.

## Indexing và quy mô

- Một `library_id` dùng chung cho mọi tính năng; index không tự phân nhóm mọi cặp.
- Lưu location membership, checkpoint, config snapshot và lịch sử lượt quét; không coi quét lỗi/hủy/thư mục không truy cập được là file bị xóa.
- Pause/cancel tại ranh giới an toàn; dữ liệu đã commit vẫn tái sử dụng được. Resume sau restart requeue công việc chưa hoàn tất, xác minh lại file/model.
- Inference session lazy, dùng lại, không nạp model khi chỉ đọc statistics. Giới hạn worker và memory, tránh nhân số luồng ORT.
- Mục tiêu index 50k–100k không đồng nghĩa phân nhóm được 100k. Giữ giới hạn 500 ảnh/2.000 mặt của các thuật toán hiện tại tới khi có thay thế đã kiểm chứng; không chỉ bỏ guard.

## Các mốc có thể bàn giao

1. Cache engine: migration, candidates, processed detections, SFace, artifacts; tích hợp luồng hiện tại, test cold/warm/restart/threshold/multi-face/no-face.
2. Incremental: metadata, strict verification, nội dung trùng/di chuyển/thay đổi, checkpoint và lỗi theo công đoạn.
3. Thư viện chung: mọi màn đọc cùng library đã lưu; phục hồi sau restart, quét một lần cho mọi mô hình. Các giới hạn của chức năng nhóm vẫn riêng.
4. Quản lý: pause/resume/retry/history, clear theo model có xác nhận, orphan cleanup, statistics. UI chính chỉ thư viện/tiến độ/kết quả; kỹ thuật trong phần nâng cao.
5. Quy mô: streaming discovery, truy vấn phân trang và đo memory với dữ liệu thực; không áp ma trận N×N cho toàn thư viện lớn.

## Nghiệm thu

- Không hồi quy DINOv2/CLI/UI hiện có; cache cũ còn đọc được.
- Hit/restart không thực thi YuNet/SFace; instrumentation đếm tại lời gọi inference.
- Đổi detection trong coverage tái dựng đúng direct inference; thay NMS/scale không gán nhầm embedding.
- Zero-face hit, face crop hỏng/thiếu phục hồi, blob invalid thành miss.
- Nội dung trùng dùng cùng inference nhưng đường dẫn kết quả vẫn đầy đủ; đổi tên không mất cache; cập nhật nội dung không ảnh hưởng bản sao khác.
- Hủy/lỗi giữ kết quả đã commit và snapshot thành công trước đó.
- Test model/alignment version, candidate tie/truncation, mtime fast/strict, artifact lifecycle, crash giữa ghi file và DB.
- Rust tests, desktop cargo check/build và frontend build; báo đúng những lệnh đã chạy. Benchmark có dữ liệu và inference counters, không bịa tốc độ hay độ chính xác danh tính.

## Ngoài phạm vi

Không thêm nhận dạng danh tính có tên, hybrid search, mô hình anime mới, HNSW/ANN, SIMD, GPU hoặc thuật toán nhóm mới. Không tự khẳng định YuNet/SFace chính xác trên nhân vật minh họa. Thay đổi giao diện tổng thể là đợt riêng sau khi dữ liệu dùng chung ổn định.
