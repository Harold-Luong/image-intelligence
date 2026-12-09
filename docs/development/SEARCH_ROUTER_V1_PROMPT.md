# Prompt triển khai Search Strategy Router — V1

> Loại: yêu cầu triển khai cho phiên AI tiếp theo. Ngày: 2026-12-09.
> Trạng thái: **Planned** — mới lưu prompt, chưa triển khai router hoặc chạy kiểm thử cho router.
> Đây là mốc riêng của V1, không đổi số Phase trong [roadmap](ROADMAP.md). Phase 2 của roadmap hiện tại vẫn là Exact search/CPU.

**Cập nhật baseline UI 2026-12-09:** đã có [SearchWorkspace.vue](../../desktop/src/components/SearchWorkspace.vue) dùng chung ảnh mẫu, lựa chọn Visual/Face và nút Tìm kiếm thủ công; các component tìm kiếm được nhúng vào workspace. IPC/backend vẫn là hai nhánh hiện có, **chưa có router backend thống nhất**. Khi thực hiện prompt, tái sử dụng UI này, không xây lại hai màn riêng hoặc coi UI đã hoàn thành toàn bộ mốc router. Xem [hướng dẫn Desktop](../guides/DESKTOP.md).

## 1. Cách sử dụng và nhiệm vụ

Khi người dùng yêu cầu thực hiện tài liệu này, hãy triển khai Search Strategy Router theo phạm vi bên dưới: đọc mã thực tế, lập kế hoạch ngắn, sửa backend/UI, kiểm thử và cập nhật tài liệu. Không dừng ở bản thiết kế nếu đã được yêu cầu triển khai. Nếu chỉ được yêu cầu đọc hoặc đánh giá, không tự sửa source.

Mục tiêu là thống nhất việc điều phối hai luồng tìm kiếm **Visual** và **Face**, tái sử dụng engine và cache hiện có. Router không phải thuật toán tìm kiếm mới, không bảo đảm tăng độ chính xác và không mở rộng quy mô V1.

Không cần hỏi lại các quyết định phạm vi đã chốt trong tài liệu này. Nếu gặp blocker, ghi rõ nguyên nhân và tiếp tục phần độc lập có thể hoàn thành; không tự mở rộng sang tính năng đã hoãn.

## 2. Quyết định sản phẩm đã chốt

- V1 giữ giới hạn hiện tại: tối đa **500 ảnh** trong các snapshot/luồng tìm kiếm và phân nhóm áp dụng; luồng khuôn mặt giữ thêm giới hạn **2.000 mặt**.
- Không gỡ guard để tìm trên toàn bộ thư viện lớn. Library indexing/membership có phạm vi riêng; không tự thêm giới hạn 500 cho tầng lưu trữ hoặc mọi CLI.
- Visual hỗ trợ **1–20 ảnh mẫu**, tái sử dụng Single/Multi-reference hiện có.
- Face hỗ trợ **một ảnh mẫu**, cho phép chọn một hoặc nhiều mặt trong ảnh đó.
- Giữ hành vi Face hiện tại: không chọn mặt cụ thể thì dùng tất cả mặt hợp lệ, theo nghĩa **A hoặc B**; không coi các mặt là cùng danh tính và không lấy trung bình thành một vector nhân vật.
- Người dùng quyết định Visual hoặc Face. Không đổi mode chỉ vì ảnh có/không phát hiện được mặt.
- Hybrid, nhiều ảnh mẫu khuôn mặt và xử lý vượt giới hạn V1 dành cho cập nhật sau.
- Xử lý ảnh, metadata và vector cục bộ/offline. Không thêm model, dịch vụ mạng hoặc telemetry.
- Giữ chức năng hiện tại, CLI, dữ liệu người dùng, ảnh nguồn và cache hợp lệ.

## 3. Tài liệu và mã cần đọc trước

Kiểm tra `git status`, diff và hướng dẫn repository áp dụng trước khi chỉnh sửa. Không ghi đè thay đổi của người dùng. Các đường dẫn dưới đây là điểm bắt đầu; đối chiếu lại nếu source đã thay đổi.

| Nhóm | Nguồn |
| --- | --- |
| Trạng thái, quy tắc | [Implementation status](IMPLEMENTATION_STATUS.md), [roadmap](ROADMAP.md), [guidelines](../DOCUMENTATION_GUIDELINES.md), [testing](TESTING.md) |
| Kiến trúc | [Project flow](../architecture/PROJECT_FLOW.md), [AI models](../architecture/AI_MODELS.md) |
| Visual | [Image retrieval](../features/IMAGE_RETRIEVAL.md), [multi-scale](../algorithms/MULTISCALE_RETRIEVAL.md), [retrieval engine](../../src/image_retrieval.rs), [multi-reference engine](../../src/multireference_retrieval.rs), [reference fusion](../../src/reference_fusion.rs) |
| Vùng ảnh | [multiscale.rs](../../src/multiscale.rs), [multi-scale scoring](../../src/multiscale_similarity.rs), [multi-scale retrieval](../../src/multiscale_retrieval.rs) |
| Face | [Face search](../features/FACE_SEARCH.md), [face search engine](../../src/face_engine/search.rs), [processing](../../src/face_engine/processing.rs), [folder](../../src/face_engine/folder.rs) |
| Cache và thư viện | [Visual cache](../storage/VISUAL_CACHE.md), [Face cache](../storage/FACE_CACHE.md), [Library](../storage/LIBRARY.md), [embedding cache](../../src/embedding_cache.rs), [face cache](../../src/face_engine/cache.rs) |
| IPC và điều phối | [Visual commands](../../desktop/src-tauri/src/retrieval_commands.rs), [Face commands](../../desktop/src-tauri/src/face_commands.rs), [operation state](../../desktop/src-tauri/src/operation_state.rs), [search control](../../src/search_control.rs), [library commands](../../desktop/src-tauri/src/library_commands.rs) |
| UI | [SearchWorkspace.vue](../../desktop/src/components/SearchWorkspace.vue), [ImageRetrieval.vue](../../desktop/src/components/ImageRetrieval.vue), [FaceLibrarySearch.vue](../../desktop/src/components/FaceLibrarySearch.vue), [App.vue](../../desktop/src/App.vue) |

Các tài liệu trong `docs/archive/` chỉ là lịch sử/thiết kế tham khảo; không lấy checklist hoặc số test cũ làm bằng chứng trạng thái hiện tại.

## 4. Baseline cần tái sử dụng

- Global DINOv2, Multi-scale và Multi-reference Visual đã có implementation.
- Multi-scale hiện có **Global, Full Image, Upper Region, Lower Region**. Upper/Lower lấy toàn chiều rộng và 65% chiều cao, chồng lấn khoảng 30%. Không có bộ Top/Middle/Bottom riêng; không thêm hoặc đổi cách cắt vùng trong đợt này.
- Cache DINOv2 theo nội dung/model/view; cache YuNet candidates/detections, SFace và artifacts đã có.
- Face search hiện dùng một `FaceSelection` từ một ảnh mẫu, xếp hạng theo cặp mặt tốt nhất và gom kết quả theo ảnh.
- Ngưỡng detection có thể cấu hình và tái sử dụng candidate cache trong coverage. Đây không phải adaptive threshold tự động.
- Request ID, cancellation, progress, khóa điều phối và lazy inference đã có ở các luồng; kiểm tra rồi tái sử dụng.
- Duplicate detection và face grouping đã có chức năng riêng. Giữ nguyên chúng; chưa đưa qua router tìm kiếm trong đợt này.
- Chưa có fusion giữa điểm Visual và Face được kiểm chứng. Fusion nhiều ảnh mẫu DINOv2 không thay thế fusion DINOv2–SFace.

## 5. Phạm vi triển khai

### 5.1. Search Intent và Search Mode

Tạo kiểu Search Mode nhất quán giữa Rust và TypeScript, chỉ có hai mode được hỗ trợ:

| Mode | Ý định người dùng | Tùy chọn giữ lại |
| --- | --- | --- |
| Visual | Tìm ảnh có đặc trưng hình ảnh tương đồng | Standard/Global, Multi-scale, view/cross-view/scoring, nhiều ảnh mẫu và fusion hiện có |
| Face | Tìm ảnh chứa mặt tương đồng với mặt mẫu | Một ảnh mẫu, lựa chọn mặt, ngưỡng so khớp, loại ảnh mẫu và cấu hình detection hiện có |

V1 ánh xạ lựa chọn rõ ràng của người dùng sang mode. Không cần thêm một hệ thống suy luận Search Intent, phân loại ảnh hoặc một bộ enum trùng lặp nếu chưa có nhu cầu độc lập.

Giữ nguyên mặc định, miền giá trị và ý nghĩa threshold/Top-K của từng engine. Không dùng một ngưỡng chung để ngầm coi điểm Visual và Face tương đương. Không biến cosine thành xác suất danh tính.

### 5.2. Router và kiến trúc tối thiểu

Tạo entry point backend chung cho **yêu cầu tìm kiếm Visual/Face**. Chọn vị trí module theo dependency thực tế để Rust engine không phụ thuộc Tauri/UI. Dùng enum dispatch hoặc adapter nhỏ; không bắt buộc trait framework.

Router chịu trách nhiệm:

1. Validate mode, reference, lựa chọn mặt, options và search scope.
2. Kiểm tra snapshot/library và trạng thái đầu vào phù hợp với nhánh được chọn.
3. Điều phối request ID, cancellation, progress và gọi engine tương ứng.
4. Chuẩn hóa phần chung của response/error, giữ chi tiết kết quả từng nhánh.

Không đưa inference, vector math, scoring hay SQL cache vào router. Engine hiện có tiếp tục quyết định cache hit/miss, model fingerprint và phần cần inference.

Không bắt buộc xây riêng Search Execution Planner, Model Registry, Cache Integration Layer hoặc hệ thống plugin. Chỉ thêm abstraction khi code cần sử dụng ngay. Lệnh import/preview/detection/preparation và nhóm ảnh không bắt buộc gom vào một endpoint search.

Giữ command cũ làm wrapper tương thích nếu cần. Hai nhánh tìm kiếm trong workspace phải sử dụng router cho thao tác tìm; không chỉ thêm router không được gọi.

### 5.3. Hợp đồng request/response

Ưu tiên tái sử dụng kiểu hiện tại. Dùng payload phân biệt theo mode để tránh tổ hợp tham số không hợp lệ.

Request cần biểu diễn:

- `request_id`, mode và scope/snapshot/library hiện tại.
- Visual: danh sách 1–20 ảnh mẫu cùng retrieval, multi-scale và reference fusion options.
- Face: một ảnh mẫu/processing reference và danh sách face ID thuộc đúng ảnh mẫu đó, cùng tùy chọn Face hiện có.

Face request nhiều ảnh phải trả lỗi rõ ràng, không âm thầm lấy ảnh đầu tiên. Không coi ID mặt theo phiên là ID danh tính bền vững. Xác minh ảnh/snapshot/config chưa hết hiệu lực trước khi dùng lại kết quả.

Response có phần chung: request ID, mode thực thi, trạng thái, thời gian và warnings; payload kết quả theo mode giữ điểm, matched faces hoặc chi tiết view/fusion đang có. Có thể dùng kết quả native của engine bên trong envelope thay vì sao chép toàn bộ cấu trúc.

Điểm không khả dụng dùng `None`/`null` hoặc variant phù hợp, không thay bằng 0. Giữ thứ tự deterministic, threshold, exclusions và hành vi xử lý reference lỗi hiện có. Không ép mọi nhánh vào một `final_score` pha trộn.

Nếu báo diagnostics, phân biệt model thuộc pipeline, model thực sự được load và số lần inference mới. Không tạo số đếm giả khi engine chưa có instrumentation.

### 5.4. Image Context và trạng thái khả dụng

Khi import, tái sử dụng kiểm tra ảnh/đường dẫn/kích thước hiện có. Không chạy YuNet/SFace chỉ để phục vụ Visual. Khi người dùng vào Face hoặc yêu cầu tìm mặt, tái sử dụng detection pipeline/cache; SFace chỉ tạo embedding khi thao tác cần.

Biểu diễn đủ trạng thái để phân biệt: chưa phân tích, đang phân tích, phân tích xong không phát hiện mặt, có mặt hợp lệ, lỗi và đã hủy. Không cần một Image Context Analyzer lớn nếu dữ liệu sẵn có đủ dùng.

- Chưa phân tích mặt không có nghĩa Face không được hỗ trợ; cho phép người dùng chọn Face để bắt đầu chuẩn bị.
- Không phát hiện mặt không có nghĩa ảnh không có người.
- Có mặt không có nghĩa chắc chắn cùng danh tính hoặc chất lượng nhận diện tốt.
- Model availability phụ thuộc nhánh và yêu cầu của engine/cache hiện có. Không load tất cả model để kiểm tra; không hứa tìm được khi model file mất chỉ vì có cache, nếu fingerprint/engine vẫn cần file đó.
- Cache/context chỉ dùng lại khi nội dung, config và model còn tương thích; không chỉ dựa vào đường dẫn.
- Không thêm quality score hoặc tự hạ ngưỡng detection để cố tìm mặt.

### 5.5. Model routing và cache

| Mode | Pipeline | Quy tắc |
| --- | --- | --- |
| Visual | DINOv2 | Dùng cache theo view; chỉ inference phần thiếu, không gọi nhánh Face |
| Face | YuNet + SFace | Dùng candidates/detections và embedding cache tương thích; không gọi DINOv2 |

Giữ lazy initialization, tái sử dụng session và giới hạn đồng thời hiện tại. Không khởi tạo model chỉ vì đổi mode. Không thêm migration, đổi cache key hoặc preprocessing nếu router không yêu cầu. Cache miss/invalid là đường xử lý bình thường, không phải lỗi người dùng mặc định.

### 5.6. UI và vòng đời request

Giữ workspace tìm kiếm chung và design system hiện có. Người dùng chọn ảnh, chọn Visual/Face rồi bấm Tìm kiếm; không tự tìm khi import hoặc đổi mode. Tái sử dụng các component hiện có; không thiết kế lại giao diện trong đợt router. Nhãn/thông báo phải giúp người dùng biết loại tìm kiếm đang thực hiện.

- Giữ lựa chọn view, fusion, nhiều ảnh mẫu Visual và chọn mặt của Face.
- Face giải thích rõ: không chọn riêng thì dùng tất cả mặt hợp lệ, khớp bất kỳ mặt nào.
- Hiển thị lỗi model, ảnh hỏng, không phát hiện mặt, reference/snapshot hết hiệu lực và không có kết quả một cách phân biệt.
- Không fallback tự động giữa Visual và Face. Backend từ chối mode không hỗ trợ; UI không hiển thị Hybrid như tính năng khả dụng.
- Nếu ảnh/mode/scope thay đổi trong khi có request, hủy hoặc vô hiệu hóa request cũ. Progress, result, error và khối hoàn tất của request cũ đều không được ghi đè trạng thái request mới.
- Dùng cơ chế khóa/cancellation đang có; tránh deadlock do router và adapter cùng lấy một khóa. Cancellation không chờ khóa đang bị worker giữ mới gửi được tín hiệu.
- Giữ cache hợp lệ đã ghi và snapshot thành công trước khi request bị hủy/lỗi.

## 6. Ngoài phạm vi — Deferred

- Hybrid/Smart Search, score normalization và fusion giữa DINOv2/SFace; không tạo placeholder Hybrid trong UI.
- Nhiều ảnh mẫu khuôn mặt, face reference bank, identity management hoặc tự suy luận các mặt cùng nhân vật.
- Adaptive model/reference weighting, quality assessment, outlier detection và tự đề xuất mode.
- Đổi vùng thành Top/Middle/Bottom; ROI, patch matching hoặc thêm model.
- ANN/HNSW, SIMD/GPU, clustering mới, mở giới hạn 500 ảnh/2.000 mặt.
- Quota/eviction cache, retention, multi-root library hoặc rewrite cache.
- Gộp duplicate/grouping vào router, refactor toàn bộ UI/CLI hoặc sửa hành vi không liên quan.
- Tự triển khai module rỗng cho các tính năng tương lai.

Kiểm chứng bộ cài trên máy sạch vẫn là công việc phát hành riêng; router hoàn tất không đồng nghĩa V1 đã nghiệm thu production.

## 7. Kiểm thử và nghiệm thu

Ưu tiên test hành vi ở ranh giới adapter/router và regression hiện có, không viết lại toàn bộ test engine hoặc chỉ kiểm tra enum tự ánh xạ sang chính nó.

Các tình huống cần bằng chứng:

- Visual một/nhiều ảnh mẫu, Global/Multi-scale giữ ranking, threshold, Top-K, exclusions và chi tiết score như trước.
- Face một/nhiều mặt trong một ảnh; bỏ chọn hết giữ nghĩa OR; face ID không thuộc reference bị từ chối; nhiều ảnh Face bị từ chối rõ.
- Visual không đi vào Face; Face không đi vào Visual. Spy/counter kiểm tra lời gọi thực tế; với model thật, đếm inference tại engine nếu môi trường cho phép.
- Cache hit tương thích không inference thừa; cache miss/config đổi chỉ xử lý phần cần thiết theo hợp đồng cache hiện có.
- Ảnh lỗi, không phát hiện mặt, model thiếu/load lỗi, cache hỏng, reference/snapshot hết hiệu lực và kết quả rỗng được xử lý đúng.
- Hủy, đổi mode/ảnh, kết quả/progress/error đến muộn và hoàn tất request cũ không làm hỏng request mới hoặc xóa cache hợp lệ.
- Giữ guard 500 ảnh/2.000 mặt; có thể dùng fixture/mock nhỏ để kiểm tra vượt ngưỡng, không cần benchmark lớn.
- UI hai màn sử dụng router, chọn mặt đúng và thông báo trạng thái/lỗi rõ.
- Các CLI và chức năng không chuyển qua router vẫn tương thích.

Đọc [Testing](TESTING.md) trước khi chạy. Các lệnh kiểm tra cơ bản dự kiến, PowerShell từ repository root:

```powershell
cargo fmt --all -- --check
cargo fmt --manifest-path desktop/src-tauri/Cargo.toml --all -- --check
cargo test --locked
cargo test --locked --manifest-path desktop/src-tauri/Cargo.toml --lib
git diff --check
```

Tại thư mục `desktop`, chạy `npm.cmd run build`. Thêm build/backend/native smoke theo thay đổi thực tế và hướng dẫn Testing. Test ONNX/native chỉ báo đạt khi đã chạy với model/môi trường thật; test mock không chứng minh không inference trên model thật.

Chỉ benchmark nếu dữ liệu và môi trường sẵn có: bộ nhỏ đại diện, có thể 50/100/500 ảnh, không vượt 2.000 mặt. Đo cold/warm, thời gian tìm, cache và inference count trước/sau khi phù hợp. Không yêu cầu 1k/10k/50k ảnh, không dùng ảnh người dùng để clear cache hoặc thử lỗi phá hủy. Dùng data root/fixture riêng cho smoke và maintenance.

Ghi command, ngày, dataset, cấu hình/profile, pass/fail/ignored/not run và lý do. Không sao chép số test/benchmark lịch sử thành kết quả mới; không suy accuracy danh tính từ fixture tổng hợp.

## 8. Trình tự thực hiện và checklist

Khi bắt đầu triển khai, cập nhật trạng thái từng mục bằng **Planned / In Progress / Implemented / Tested / Deferred**. Chỉ đánh dấu Tested với bằng chứng kiểm tra tương ứng.

| Công việc | Trạng thái ban đầu |
| --- | --- |
| Đọc source hiện tại, ghi các điểm tái sử dụng và delta thiết kế | Planned |
| Thiết kế mode, request/response và error theo hai nhánh | Planned |
| Router và adapter gọi engine/cache hiện có | Planned |
| Tích hợp hai màn UI, context tối thiểu và vòng đời request | Planned |
| Unit/integration/regression và UI smoke liên quan | Planned |
| Đo hiệu năng trong phạm vi V1 nếu môi trường cho phép | Planned |
| Cập nhật tài liệu và bàn giao | Planned |
| Các mục ngoài phạm vi tại phần 6 | Deferred |

Trước sửa source, ghi kế hoạch ngắn và quyết định mapping API thực tế vào tài liệu này. Không tạo thêm một bản kế hoạch dài trùng lặp. Sau mỗi phần, đối chiếu acceptance và xử lý lỗi phát hiện được trong phạm vi.

Hoàn tất khi hai nhánh tìm kiếm trong workspace dùng router, hai mode hoạt động đúng hợp đồng, cache/guard/hành vi cũ được giữ, request lỗi/hủy không làm sai UI, các kiểm tra liên quan đã được chạy và giới hạn còn lại được báo rõ. Không yêu cầu Hybrid hoặc multi-reference Face để chốt mốc này.

## 9. Tài liệu và báo cáo bàn giao

Cập nhật [implementation status](IMPLEMENTATION_STATUS.md), [roadmap](ROADMAP.md) và trang feature/architecture/testing bị ảnh hưởng theo [guidelines](../DOCUMENTATION_GUIDELINES.md). Không đổi số Phase gốc, sửa lịch sử archive hoặc đánh dấu production-ready chỉ vì build pass.

Báo cáo cuối cần có:

- Phạm vi thực tế đã triển khai và các file chính.
- Engine/cache được tái sử dụng; API/UI nào thay đổi, command nào giữ tương thích.
- Hai mode, giới hạn đầu vào và model routing thực tế.
- Kết quả test/build/native/benchmark đã chạy; phần chưa chạy và lý do.
- Hạn chế, blocker còn lại và các mục Deferred.

Nếu phải dừng giữa chừng, lưu điểm tiếp tục, file đã sửa, lệnh đã chạy và lỗi còn mở để AI phiên sau tiếp tục được. Không đánh dấu hoàn tất khi mới có thiết kế hoặc router chưa nối vào UI.
