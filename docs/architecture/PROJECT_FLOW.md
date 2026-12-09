# Kiến trúc và luồng dự án

> Mô tả implementation, đối chiếu source ngày 2026-12-09. Trạng thái và việc chưa có nằm trong [implementation status](../development/IMPLEMENTATION_STATUS.md).

## Thành phần

| Lớp | Mã nguồn | Trách nhiệm |
| --- | --- | --- |
| UI | [App.vue](../../desktop/src/App.vue), [LibraryPanel.vue](../../desktop/src/components/LibraryPanel.vue) | Chọn thư viện chung, cấu hình phân tích, progress, history; giữ các màn chức năng trong phiên |
| Tauri | [lib.rs](../../desktop/src-tauri/src/lib.rs), [library_commands.rs](../../desktop/src-tauri/src/library_commands.rs), [face_commands.rs](../../desktop/src-tauri/src/face_commands.rs), [retrieval_commands.rs](../../desktop/src-tauri/src/retrieval_commands.rs) | IPC trực tiếp tới Rust, cấp quyền ảnh cục bộ, `spawn_blocking`, progress qua `Channel` |
| Điều phối | [operation_state.rs](../../desktop/src-tauri/src/operation_state.rs), [search_control.rs](../../src/search_control.rs) | Guard thao tác, RAII, request ID và cancellation flag; tránh tác vụ tệp xung đột |
| Indexing | [library.rs](../../src/library.rs), [engine.rs](../../src/library/engine.rs) | Membership/generation, discovery tuần tự, checkpoint từng ảnh, fast/strict, model lazy |
| AI | [model.rs](../../src/model.rs), [face_engine](../../src/face_engine/mod.rs) | DINOv2, YuNet, SFace; xem [hợp đồng model](AI_MODELS.md) |
| Storage | [embedding_cache.rs](../../src/embedding_cache.rs), [face cache](../../src/face_engine/cache.rs), [maintenance.rs](../../src/library/maintenance.rs) | SQLite, model/content/version keys, artifact và selective clear |

```mermaid
flowchart TD
    A[Mở Desktop] --> B[Đọc library membership từ SQLite]
    A --> C[Chọn hoặc cập nhật thư viện]
    C --> D[Discovery và xử lý từng ảnh]
    D --> E[Kiểm tra cache / chạy model còn thiếu]
    E --> F[Ghi item và checkpoint]
    F --> G[Công bố generation khi hoàn tất]
    G --> B
    B --> H[Snapshot tương tác trong giới hạn]
    H --> I[Tìm ảnh và nhóm ảnh]
    H --> J[Tìm mặt và nhóm mặt]
    H --> K[Kiểm tra bản trùng]
    K --> L[Xác nhận chuyển bản trùng vào Thùng rác]
    L --> C
```

## Indexing và phục hồi

Một library có một root chuẩn hóa, tùy chọn đệ quy và mode `all`, `visual` hoặc `faces`. Discovery ghi danh sách vào SQLite; processing tái sử dụng session và chạy từng ảnh. Không tính ma trận cặp trên toàn bộ library khi indexing. Các trạng thái từng công đoạn và lỗi được ghi cùng item; lịch sử là các generation riêng.

Chỉ lượt hoàn tất công bố membership mới. Hủy/tạm dừng/lỗi điều phối giữ membership thành công trước, nhưng cache và checkpoint đã ghi vẫn dùng lại. Lỗi riêng từng ảnh không làm thất bại toàn bộ lượt. Khi mở app, lượt `pending/running/discovering` chuyển `interrupted`; người dùng tiếp tục từ lịch sử. Resume sau discovery dùng danh sách cũ, cập nhật mới mới phát hiện ảnh thêm. Chi tiết schema và maintenance ở [Library](../storage/LIBRARY.md).

`LibraryStore::visual_snapshot` phục hồi vector tương thích mà không chạy ONNX; với mode `faces`, snapshot vẫn có đường dẫn cho duplicate detection và không cần DINOv2. Library trên 500 ảnh vẫn lưu và phân trang được nhưng không dựng visual snapshot tương tác. Face commands lấy membership qua `paths_for`; nếu không có library chung tương ứng, còn hỗ trợ quét thư mục riêng. Phục hồi face search có nhánh cache-only cho library đã phân tích mặt và nằm trong giới hạn.

## Vòng đời dữ liệu

| Dữ liệu | Bền vững hay trong phiên? |
| --- | --- |
| Membership, cấu hình theo scan, history, checkpoint | SQLite `library_*` và `libraries` |
| DINOv2 vector / YuNet candidate và detection / SFace vector | SQLite theo khóa nội dung/model/version |
| Aligned face, thumbnail | Artifact cache bền vững; có thể tạo lại khi thiếu/hỏng |
| `ScanSnapshot`, `FeatureMemory` | RAM; phục hồi/tạo lại từ cache tương thích |
| Snapshot face search và face grouping | RAM, kết quả độc lập nhưng có thể cùng membership/cache |
| Query selection, gallery, ma trận nhóm, duplicate report | Trong phiên; không phải dữ liệu danh tính lưu bền |

Đổi/cập nhật library vô hiệu hóa phiên dọn bản trùng cũ. Guard không khóa các phần mềm khác sửa ảnh trên đĩa; cần freshness checks và cập nhật thư viện. Hủy chờ checkpoint kế tiếp, không ngắt ONNX giữa inference.

## Luồng tính năng

- [Image retrieval](../features/IMAGE_RETRIEVAL.md): chuẩn bị mẫu, kiểm tra ứng viên trong snapshot, tính điểm chính xác, threshold rồi Top-K; không bị giới hạn bởi nhóm ảnh.
- [Scoring và nhóm](../algorithms/SIMILARITY_SCORING.md), [multi-scale](../algorithms/MULTISCALE_RETRIEVAL.md): phân biệt điểm từng cặp vùng với fusion giữa các ảnh mẫu.
- [Face search](../features/FACE_SEARCH.md), [face grouping](../features/FACE_FOLDER_GROUPING.md): YuNet → alignment → SFace, tách biệt DINOv2.
- [Duplicate detection](../features/DUPLICATE_DETECTION.md): hash và so khớp toàn ảnh, không dùng cosine AI làm điều kiện dọn.

So sánh trực tiếp hai ảnh qua [commands.rs](../../desktop/src-tauri/src/commands.rs) nạp DINOv2 và tính vector A/B, chưa dùng cache SQLite. CLI `scan` cũng là luồng riêng, không kế thừa toàn bộ giới hạn/cache của Desktop. [CLI](../guides/CLI.md) nêu rõ từng entry point.

## Tài nguyên và packaging

[storage_paths.rs](../../desktop/src-tauri/src/storage_paths.rs) chọn data/local directory Tauri hoặc root tuyệt đối `IMAGE_INTELLIGENCE_DATA_DIR`. [library_commands.rs](../../desktop/src-tauri/src/library_commands.rs) và face session có fallback `resource_dir/models`; các command visual khác vẫn dựa `CARGO_MANIFEST_DIR`. [tauri.conf.json](../../desktop/src-tauri/tauri.conf.json) bật bundle nhưng không khai báo model resources. Vì vậy build thành công chưa chứng minh có bộ cài mang sang máy sạch chạy được.
