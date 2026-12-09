# Handoff: Unified AI Cache

> Tài liệu lịch sử từ đợt triển khai trước; không phải trạng thái hiện hành. Xem [implementation status](../development/IMPLEMENTATION_STATUS.md) và [roadmap](../development/ROADMAP.md). Các kết quả bên dưới chưa được chạy lại trong lần audit tài liệu.

Đặc tả: [UNIFIED_CACHE_IMPLEMENTATION.vi.md](UNIFIED_CACHE_SPECIFICATION.md).

## Trạng thái

Đã triển khai cache engine, incremental indexing, thư viện dùng chung lưu bền và quản lý cache. Discovery/processing chạy tuần tự có checkpoint, danh sách ảnh phân trang. Chưa nghiệm thu toàn bộ Phase 1 trên 50k–100k ảnh thực khác nhau. Hướng dẫn sử dụng và schema: [UNIFIED_LIBRARY.vi.md](../storage/LIBRARY.md).

## Các phần đã bổ sung

- `src/library.rs`: membership, cấu hình/lịch sử lượt quét, checkpoint theo ảnh, pause/cancel/resume/retry, khôi phục lượt bị gián đoạn và phân trang keyset. Chỉ công bố generation sau khi hoàn tất; lỗi/hủy không thay thư viện thành công trước.
- `src/library/engine.rs`: chế độ all/visual/faces, strict/fast, DINOv2 và face session lazy, đọc/giải mã có hạn mức, inference dùng đúng byte đã hash. Không gom toàn thư viện vào RAM hoặc tạo ma trận cặp khi indexing.
- `src/library/maintenance.rs`: statistics không nạp model; clear riêng DINOv2/YuNet/SFace; dọn artifact mồ côi có xác nhận, kiểm tra tham chiếu và phạm vi đường dẫn. Giữ membership, lịch sử, exclusions và ảnh nguồn.
- Migration `library` v2 bổ sung bộ đếm được cập nhật cùng item bằng trigger, tránh COUNT toàn bảng trên mỗi tiến độ. Migration v1 → v2 có test giữ lịch sử. Mở kết nối vào schema hiện hành không lấy write lock; sửa lỗi SQLite locked gặp ở native cancel.
- `src/face_engine/{cache,processing,folder}.rs`: single-image indexing, snapshot từ membership đã lưu, chế độ phục hồi cache không được chạy YuNet/SFace. Thay đổi strict setting và ghi location không còn phát sinh write dư thừa cho từng ảnh không đổi.
- `desktop/src-tauri/src/library_commands.rs`, `storage_paths.rs`: IPC, điều phối scan/maintenance, data root riêng qua `IMAGE_INTELLIGENCE_DATA_DIR`, phục hồi thư viện khi mở app. Thao tác phục hồi mặt có thể tạo lại artifact nên dùng cùng khóa điều phối.
- `desktop/src/components/LibraryPanel.vue`, `App.vue`: thư viện chung, tùy chọn phân tích, tiến độ, tạm dừng/hủy, tiếp tục/thử lại từ lịch sử, trạng thái từng công đoạn, danh sách phân trang, dung lượng và xác nhận dọn cache. Giữ UI/snapshot cũ khi lượt mới bị hủy.
- `src/bin/library_cli.rs`: index/status/history/files/control/resume/retry/clear/cleanup để kiểm tra offline.
- `examples/benchmark_library.rs`, `examples/benchmark-library.ps1`, `desktop/scripts/smoke-library.mjs`: benchmark có counter inference, wrapper đo peak working set Windows và smoke test qua WebView2 trên dữ liệu riêng.

## Hợp đồng giữ nguyên

- DINOv2 giữ bảng `embeddings`, SHA-256/model/view keys, decode/tiền xử lý cũ và kiểm tra norm.
- YuNet tái dựng threshold → stable sort → top 5.000 từng scale → local NMS; multiscale thêm global NMS. SFace gắn aligned input chính xác, không dùng chỉ số mặt.
- Cache artifacts bền vững không bị xóa khi release/Drop session; aligned/thumbnail hỏng được tạo lại.
- Detection mặc định 0.60, phạm vi 0.30–0.95; desktop recognition 0.50, CLI compare 0.363.
- Tìm/nhóm giữ giới hạn 500 ảnh / 2.000 mặt. Chế độ chỉ khuôn mặt vẫn cấp membership cho kiểm tra bản sao mà không yêu cầu model DINOv2.

## Kiểm chứng ngày 09/12/2026

- `cargo test --locked`: 108 unit tests passed; 3 integration tests yêu cầu model được đánh dấu ignored trong lệnh mặc định. Các test mới bao phủ migration, write contention, pause/resume/cancel/interruption, retry lỗi theo công đoạn, đối soát xóa, giữ nội dung trùng, 501 ảnh/phân trang, fast/strict khi stamp không đổi, phục hồi DINO không nạp model, clear theo model và cleanup không xóa artifact đang tham chiếu.
- Tauri library tests: 4 passed, 1 ignored (Recycle Bin integration, không chạy trên ảnh người dùng).
- `cargo build --locked --manifest-path desktop/src-tauri/Cargo.toml` và `npm.cmd run build`: thành công. `cargo fmt --check` ở root/backend và `git diff --check`: thành công.
- Native cold/restart dùng WebView2 + model thật, data root riêng trong `output/unified-library-smoke-final`. Membership 5 ảnh, gồm 1 ảnh hỏng; cold chạy 3 DINOv2 / 3 YuNet / 3 SFace. Warm sau khi dừng/mở tiến trình chạy 0 cả ba model. Phục hồi face snapshot có mặt hợp lệ và 0 YuNet/SFace inference. Đã kiểm tra tạm dừng/hủy/tiếp tục, nhóm ảnh, nút cập nhật trên UI, chi tiết/lọc lỗi, statistics, xác nhận clear và không tràn ngang ở 640/1280px.
- Smoke `--warm --maintenance`: clear riêng SFace/YuNet/DINOv2 trên database thử nghiệm rồi cập nhật lại; chỉ model vừa clear có inference mới, các model còn lại giữ cache hit. Orphan cleanup qua IPC thành công. Script đợi phục hồi mặt hoàn tất trước khi gửi tác vụ mới.
- Các report JSON/screenshot nằm trong `output/`, được Git ignore. Không dùng ảnh nguồn làm nơi lưu database hoặc artifact.
- `cargo run --locked --example benchmark_face_cache -- output/unified-face-fixtures-final output/unified-face-final.json`: thành công với model thật; 6 ảnh / 5 mặt hợp lệ / 1 ảnh hỏng / 2 ảnh không mặt. Warm và thay threshold đều 0 YuNet/SFace, tái dựng bbox/landmarks/confidence bằng direct inference. Fixture nhỏ có cùng scale hiệu dụng nên lượt bổ sung scale không cần inference mới; không dùng lượt này làm bằng chứng về throughput ảnh lớn.

### Số đo đã có

Release `benchmark_library`, mỗi bộ gồm tối đa 3 ảnh fixture hợp lệ, nhiều bản sao ảnh trống và 1 ảnh hỏng có chủ đích:

| Số mục | Cold | Warm sau tạo lại engine | Đọc toàn bộ qua phân trang | Peak working set Windows |
| --- | --- | --- | --- | --- |
| 1.004 | 6,179 giây | 2,449 giây | 1 ms | 286.851.072 byte (~274 MiB) |
| 100.004 | 828,952 giây | 987,510 giây | 144 ms | 286.986.240 byte (~274 MiB) |

Cả hai lượt warm đều **0 DINOv2 / 0 YuNet / 0 SFace inference**; mỗi bộ ghi đúng 1 ảnh lỗi. Bộ lớn dùng ~164,5 MB DB và giữ đủ 100.004 membership. Warm bộ lớn chậm hơn cold; chưa phân tích đầy đủ nguyên nhân, không xem đây là bằng chứng tăng tốc. Thời gian scan không gồm tạo/xóa fixture. Bộ nhớ đo toàn tiến trình, không phải riêng indexing.

Report: `output/unified-library-final-1000.json`, `output/unified-library-final-100000.json` và file `.memory.json` tương ứng. Lượt lớn hoàn tất với exit code 0; wrapper PowerShell cũ báo lỗi do mất `Process.ExitCode` khi polling. Đã sửa bằng giữ process handle, kiểm tra lại wrapper trên bộ 1.004 mục thành công. Peak lượt lớn được lấy bằng observer riêng giữ handle của đúng tiến trình đang chạy.

Theo yêu cầu người dùng, không chạy thêm bộ ảnh lớn và không coi benchmark 100k ảnh thực là điều kiện chốt phần chức năng hiện tại. Các giới hạn quy mô vẫn được giữ rõ; wrapper mặc định giảm còn 100 ảnh tổng hợp.

## Giới hạn và nghiệm thu còn lại

- Chưa có bộ 50k–100k ảnh thực khác nhau để đo tổng thời gian, phân bố lỗi và memory trên nhiều kích thước/số mặt. Benchmark nhiều bản sao tổng hợp chỉ kiểm tra membership/cache/SQLite và phân trang, không chứng minh throughput inference cho 100k nội dung khác nhau.
- Một thư viện hiện có một root với tùy chọn đệ quy. Không có quota/eviction hoặc tự xóa lịch sử; DB tăng theo số lượt quét.
- Resume/retry xác minh lại các location và dùng cache để bỏ inference đã đủ. Nếu discovery đã xong, danh sách của lượt được giữ cố định; ảnh mới thêm được phát hiện bởi lượt cập nhật mới.
- Hủy/tạm dừng chờ ranh giới ảnh hiện tại. Không ngắt model giữa inference.
- Cần thêm thử nghiệm sự cố ổ đĩa đầy, mất quyền đọc trên dữ liệu thực và đóng tiến trình giữa các bước ghi. Các lỗi/khóa DB, artifact hỏng và interruption đã có kiểm thử có kiểm soát, chưa bao phủ mọi lỗi hệ điều hành.
- Chưa kiểm chứng bộ cài production/model resource trên máy sạch. Độ chính xác nhận dạng nhân vật vẫn cần bộ ảnh gán nhãn riêng.
- Phần chức năng hiện tại được bàn giao trên nhánh riêng với commit mô tả rõ. Không force-push nhánh đã publish hoặc tuyên bố hoàn tất toàn bộ roadmap/production chỉ dựa vào benchmark tổng hợp.
