# Quy chuẩn tài liệu

## Cấu trúc và tên file

| Vị trí | Nội dung sở hữu |
| --- | --- |
| Root `README.md` | Giới thiệu, setup tối thiểu, model download/verify, build/run/test cơ bản, giới hạn lớn và navigation |
| `docs/README.md` | Mục lục toàn bộ tài liệu |
| `docs/architecture/` | Thành phần, data flow, hợp đồng model |
| `docs/features/` | Hành vi người dùng và phạm vi từng tính năng |
| `docs/algorithms/` | Công thức, ranking/fusion/grouping, các giả định và trường hợp biên |
| `docs/storage/` | Schema/migration, keys, invalidation, data lifecycle và maintenance |
| `docs/guides/` | Desktop, CLI, troubleshooting |
| `docs/development/` | Testing, evaluation, implementation status, roadmap và audit |
| `docs/archive/` | Đặc tả/handoff/kết quả theo đợt đã được thay thế |

Tên Markdown mới theo `UPPER_SNAKE_CASE.md`; `README.md` tại root/docs/desktop là các điểm vào. Không tạo file rỗng hoặc một file cho mỗi tiểu mục nhỏ. `IMPLEMENTATION_STATUS.md` và `ROADMAP.md` chỉ có một bản tại `docs/development/`; guidelines chỉ tại trang này.

## Ngôn ngữ và thuật ngữ

Dùng tiếng Việt cho tài liệu hiện hành; giữ nguyên model name, identifier, API, command, UI label, embedding, cache, snapshot, membership, threshold, Top-K, inference và fusion khi dịch làm sai nghĩa. Dùng UTF-8; ngày ISO `YYYY-MM-DD`, đơn vị rõ ràng. MB/MiB phải phân biệt khi số đo/code dùng 1024.

Hai README cũ không được đồng bộ; đợt chuẩn hóa hợp nhất vào README tiếng Việt. Chưa có quy trình đa ngôn ngữ được duy trì nên không tạo bản dịch/hậu tố `.vi.md` mới. Archive giữ ngôn ngữ và số liệu gốc, có banner tiếng Việt để tránh sửa lịch sử. Nếu sau này có chiến lược song ngữ được quyết định, ghi rõ bản gốc, người/quy trình đồng bộ và quy ước hậu tố trước khi thêm bản dịch.

## Cập nhật dựa trên source

1. Đọc Rust/frontend/Tauri/schema/config/test liên quan trước khi viết hành vi. Dẫn tới file nguồn; không lấy roadmap hoặc tên module làm bằng chứng implementation.
2. Khi đổi source, cập nhật trang sở hữu nội dung và implementation status trong cùng thay đổi. README chỉ sửa khi ảnh hưởng setup/tính năng chính/giới hạn lớn.
3. Giá trị default/guard/model path phải đối chiếu entry point cụ thể. Không áp giới hạn Desktop cho mọi CLI, detection threshold cho recognition, hoặc indexing limit cho search.
4. Ghi shell, working directory, placeholder và điều kiện trước khi chạy command. Không ghi “đã chạy/đã đạt” nếu chỉ đọc code.
5. Kiểm tra liên kết tương đối và anchor khi đổi tên/di chuyển; cập nhật mục lục. Tham chiếu đường dẫn cũ trong báo cáo lịch sử dùng code hoặc link tới bản thay thế có giải thích.

## Quản lý trạng thái và bằng chứng

`IMPLEMENTATION_STATUS.md` ghi từng thành phần: trạng thái, phạm vi xong, giới hạn, test, source, docs và việc còn lại. Dùng “có implementation”, “một phần”, “chưa triển khai”, “chưa nghiệm thu” đúng phạm vi. Một build pass không chứng minh chất lượng model, native UI hoặc production packaging.

Kết quả kiểm thử cần ngày, command, profile, pass/fail/ignored/not run và lý do. Benchmark thêm dataset, unique content, cấu hình model, cache state, machine và phương pháp đo memory; raw report có/không được lưu phải nói rõ. Không tạo con số, không suy accuracy từ synthetic fixture, không biến số test cũ thành kết quả mới. Chưa xác minh thì ghi rõ và chỉ ra bước xác minh còn thiếu.

## Tránh trùng lặp và lưu lịch sử

Mỗi quy tắc có một trang sở hữu: setup ở README, model contract ở AI models, công thức ở algorithms, schema ở storage, test command ở testing, trạng thái ở implementation status. Trang khác tóm tắt và liên kết, không sao chép bảng dài. Roadmap ghi delta còn lại, không lặp checkbox cho những việc đã có.

Chỉ đưa vào archive sau khi đọc và xác định nó là đặc tả đã triển khai, handoff hoặc kết quả theo đợt; không dựa tên file. Giữ quyết định thiết kế, acceptance, số đo và giới hạn; thêm banner về loại/ngày/nguồn thay thế. Không sửa kết quả lịch sử để khớp số test mới. Link archive có thể sửa theo vị trí hiện tại; ghi việc này trong audit.

## Mẫu tài liệu tính năng

```markdown
# Tên tính năng

> Loại: implementation / thiết kế. Ngày đối chiếu: YYYY-MM-DD.
> Nguồn: đường dẫn module, command, component và test đã đọc.

## Mục đích và phạm vi
Mô tả hành vi có source tương ứng; tách phần dự kiến.

## Sử dụng
Điều kiện đầu vào, thao tác, kết quả/lỗi/cancellation quan sát được.

## Dữ liệu và giới hạn
Đơn vị, defaults, guards, lifecycle; link algorithms/storage sở hữu chi tiết.

## Kiểm thử và phần còn lại
Link test và kết quả có ngày; ghi phần chưa chạy/chưa triển khai.

## Liên quan
Link implementation status, hướng dẫn và source.
```

Không điền mẫu bằng giả định hoặc mục rỗng. Nếu chưa có implementation, đặt trong roadmap/thiết kế và ghi rõ; không trình bày như tính năng người dùng có thể chạy.
