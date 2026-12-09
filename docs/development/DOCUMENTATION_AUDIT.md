# Kiểm kê và tái cấu trúc tài liệu

Ngày đối chiếu: 2026-12-09. Baseline mã nguồn: `1072328`. Phạm vi: 12 tệp Markdown được quản lý trong repository; không tính README của dependency/build artifact. Working tree sạch trước khi bắt đầu. Chỉ thay đổi tài liệu.

## Ánh xạ trước khi di chuyển

Bảng này được lập sau khi đọc tài liệu và kiểm tra implementation, trước khi di chuyển/hợp nhất. Đường dẫn cũ dùng code để không tạo liên kết hỏng sau khi di chuyển.

| Tài liệu cũ | Mục đích và quyết định | Đích mới |
| --- | --- | --- |
| `README.md` | Điểm bắt đầu bị lẫn hướng dẫn, công thức, kiểm thử; rút gọn và hợp nhất với bản Việt | [README](../../README.md), guides, features, algorithms, storage |
| `README.vi.md` | Bản dịch lệch phiên bản: UI cũ, thiếu multi-reference, RAM 501; hợp nhất tiếng Việt và bỏ bản song song | [README](../../README.md), [retrieval](../features/IMAGE_RETRIEVAL.md), [multi-scale](../algorithms/MULTISCALE_RETRIEVAL.md), [testing](TESTING.md), [troubleshooting](../guides/TROUBLESHOOTING.md) |
| `desktop/README.md` | Điểm vào desktop; giữ ngắn, liên kết hướng dẫn/test tập trung | [Desktop README](../../desktop/README.md), [hướng dẫn Desktop](../guides/DESKTOP.md), [testing](TESTING.md) |
| `docs/PROJECT_FLOW.vi.md` | Mô tả implementation, nhưng lifecycle thư viện lỗi thời; tách theo trách nhiệm | [Project flow](../architecture/PROJECT_FLOW.md), [AI models](../architecture/AI_MODELS.md), [scoring](../algorithms/SIMILARITY_SCORING.md), [duplicates](../features/DUPLICATE_DETECTION.md) |
| `docs/UNIFIED_LIBRARY.vi.md` | Hướng dẫn/schema đang khớp phần lớn mã nguồn; chuyển, giữ chi tiết | [Library](../storage/LIBRARY.md) |
| `docs/FACE_CACHE.vi.md` | Hợp đồng cache hiện hành; chuyển và sửa dẫn chiếu “bước tiếp theo” | [Face cache](../storage/FACE_CACHE.md) |
| `docs/FACE_FOLDER_GROUPING.vi.md` | Tính năng hiện hành, có lịch sử kiểm thử; sửa shared membership/artifact | [Face grouping](../features/FACE_FOLDER_GROUPING.md), [kiểm chứng mặt lịch sử](../archive/FACE_VERIFICATION.md) |
| `docs/FACE_SEARCH.vi.md` | Tính năng hiện hành; snapshot độc lập nhưng membership đã dùng chung | [Face search](../features/FACE_SEARCH.md), [kiểm chứng mặt lịch sử](../archive/FACE_VERIFICATION.md) |
| `docs/CACHE_HANDOFF.vi.md` | Handoff theo đợt có số đo/fixture và giới hạn; lưu lịch sử, trạng thái hiện hành chuyển sang nguồn tập trung | [Cache handoff](../archive/CACHE_HANDOFF.md), [implementation status](IMPLEMENTATION_STATUS.md) |
| `docs/UNIFIED_CACHE_IMPLEMENTATION.vi.md` | Đặc tả/prompt 08/12; phần lớn đã có code, không còn là “bước tiếp theo”; lưu hợp đồng và acceptance gốc | [Cache specification](../archive/UNIFIED_CACHE_SPECIFICATION.md) |
| `docs/IMPLEMENTATION_ROADMAP.md` | Đề xuất dài với checkbox chưa đối chiếu; giữ ý tưởng/acceptance trong lịch sử, viết roadmap theo khoảng trống thực tế | [Roadmap](ROADMAP.md), [roadmap gốc](../archive/IMPLEMENTATION_ROADMAP.md) |
| `docs/RETRIEVAL_EVALUATION.md` | Trộn protocol và báo cáo nhiều thời điểm; tách hướng dẫn hiện hành bằng tiếng Việt, bảo toàn số đo gốc | [Evaluation](RETRIEVAL_EVALUATION.md), [kết quả lịch sử](../archive/RETRIEVAL_RESULTS.md) |

Các tệp mới phục vụ điều hướng/quy ước: [mục lục](../README.md), [quy chuẩn](../DOCUMENTATION_GUIDELINES.md), báo cáo này. `IMPLEMENTATION_STATUS.md` và `ROADMAP.md` đặt trong `docs/development/`, đúng nhóm phát triển; không tạo bản trùng ở root.

## Mâu thuẫn và thông tin cần xác minh

| Phát hiện | Bằng chứng / xử lý |
| --- | --- |
| Project flow và tài liệu mặt nói chưa có persistent library | `src/library.rs`, `library_commands.rs`, `LibraryPanel.vue` đã lưu membership/history; sửa lifecycle hiện hành |
| “Desktop scanner tối đa 500” bị hiểu là giới hạn toàn bộ indexing | `LibraryStore::run` và test 501 ảnh hỗ trợ vượt guard; `visual_snapshot` và `paths_for` giữ giới hạn tương tác 500; phân biệt rõ |
| Thư viện tìm mặt “riêng” | Hai snapshot kết quả độc lập trong `FaceSession`; command lấy đường dẫn từ membership dùng chung; sửa cách diễn đạt |
| README Việt dùng Browse/Start Scan và RAM 501 | UI dùng `LibraryPanel`; `multiscale.rs` giới hạn 520 hash; cập nhật |
| Roadmap coi exact retrieval/face search/face grouping đều planned | Đã có code và test; tách baseline đã có khỏi tối ưu/multi-reference face/cluster quy mô lớn chưa có |
| Ngưỡng mặt 0.50 bị áp dụng chung cho desktop | Tìm/nhóm 0.50; so sánh thủ công trong `FaceIntelligence.vue` và CLI compare 0.363; detection CLI riêng 0.7/0.5, recognition CLI dùng detector 0.65 |
| Thiếu tải/xác minh YuNet và SFace | Đối chiếu filename trong source, hash file cục bộ và Git LFS metadata upstream; thêm hướng dẫn đủ ba model |
| Bảng số test 36/52/73/81/108 bị đọc như trạng thái hiện tại | Đưa số đo theo đợt vào archive; kết quả chạy lần này ghi riêng bên dưới |
| Benchmark 100.004 mục có thể bị hiểu là 100k ảnh khác nội dung | Giữ mô tả bản sao tổng hợp, cold/warm và memory; không suy ra throughput inference/accuracy thực |
| Handoff báo native smoke thành công nhưng report ở `output/` bị ignore | Giữ như bằng chứng được ghi nhận trước; không coi là chạy lại trong lần tài liệu này |
| Production resources | Library/face có resource fallback nhưng nhiều lệnh visual vẫn dùng manifest path; `tauri.conf.json` chưa khai báo model resources; chưa nghiệm thu máy sạch |
| Chiến lược song ngữ | Có hai README lệch nhau và nhiều docs trộn ngôn ngữ, không có quy trình đồng bộ; chọn tiếng Việt hiện hành, giữ nguyên ngôn ngữ nguồn trong archive để không sửa lịch sử |

## Kiểm tra lần này

Kết quả cuối cùng được bổ sung sau khi kiểm tra liên kết, câu lệnh, model và diff. Không tái chạy benchmark lớn hoặc thao tác trên thư viện người dùng.
