# Tài liệu Image Intelligence

Bắt đầu ở [README repository](../README.md) để setup. Tài liệu hiện hành viết tiếng Việt, giữ thuật ngữ/API tiếng Anh. Mỗi trang mô tả đúng loại thông tin; tài liệu trong archive không phải nguồn trạng thái hiện tại.

## Kiến trúc

- [Project flow](architecture/PROJECT_FLOW.md): các lớp, IPC, indexing, snapshot và lifecycle.
- [AI models](architecture/AI_MODELS.md): file/checksum, input/output, preprocessing và tài nguyên model.

## Tính năng và thuật toán

- [Image retrieval và nhóm ảnh](features/IMAGE_RETRIEVAL.md).
- [Face search](features/FACE_SEARCH.md), [face grouping](features/FACE_FOLDER_GROUPING.md).
- [Duplicate detection, keeper và cleanup](features/DUPLICATE_DETECTION.md).
- [Cosine, fusion, ranking và grouping](algorithms/SIMILARITY_SCORING.md).
- [Multi-scale retrieval](algorithms/MULTISCALE_RETRIEVAL.md): hình học view, cross-view, scoring và chi phí.

## Storage và hướng dẫn

- [Library SQLite](storage/LIBRARY.md): membership, migration, indexing, maintenance và CLI quản lý.
- [Visual cache](storage/VISUAL_CACHE.md), [Face cache](storage/FACE_CACHE.md).
- [Desktop](guides/DESKTOP.md), [CLI](guides/CLI.md), [Troubleshooting](guides/TROUBLESHOOTING.md).

## Phát triển

- [Implementation status](development/IMPLEMENTATION_STATUS.md): nguồn duy nhất về phạm vi đã có, kiểm thử, giới hạn và phần còn lại.
- [Roadmap](development/ROADMAP.md): kế hoạch, không phải tính năng đã hoàn tất.
- [Kế hoạch phân nhóm chức năng và điều hướng](development/FEATURE_NAVIGATION_REFACTOR.md): kiểm kê source, thiết kế hai nhóm Ảnh tổng thể/Nhân vật và chia phase; chưa triển khai.
- [Testing](development/TESTING.md), [Retrieval evaluation](development/RETRIEVAL_EVALUATION.md).
- [Documentation guidelines](DOCUMENTATION_GUIDELINES.md): quy tắc và mẫu tài liệu.
- [Audit và báo cáo chuyển đổi](development/DOCUMENTATION_AUDIT.md): ánh xạ tài liệu cũ, mâu thuẫn, các kiểm tra thực hiện.

## Lịch sử được bảo toàn

- [Cache handoff 09/12/2026](archive/CACHE_HANDOFF.md): ghi nhận test/native smoke/benchmark và giới hạn fixture.
- [Đặc tả cache 08/12/2026](archive/UNIFIED_CACHE_SPECIFICATION.md): yêu cầu và quyết định thiết kế gốc; phần lớn đã có implementation.
- [Roadmap gốc](archive/IMPLEMENTATION_ROADMAP.md): checklist đề xuất và acceptance; không dùng checkbox cũ để kết luận hiện trạng.
- [Retrieval results](archive/RETRIEVAL_RESULTS.md): số đo, kết quả và protocol nguyên gốc theo đợt.
- [Face verification](archive/FACE_VERIFICATION.md): kiểm chứng chức năng mặt đã được báo cáo trước audit, chưa chạy lại native.
