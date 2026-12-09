# Kiểm chứng luồng khuôn mặt — lịch sử

> Bảo toàn ghi nhận từ tài liệu trước audit 2026-12-09. Bản gốc không ghi đầy đủ ngày chạy/commit; chưa chạy lại native trong lần này. [Trạng thái hiện hành](../development/IMPLEMENTATION_STATUS.md).

## Nhóm khuôn mặt

- `cargo test --lib`: 81 test đạt, gồm 8 test mới cho phân nhóm mặt, biên ngưỡng, chống gộp dây chuyền, loại/khôi phục, đếm ảnh nguồn, chọn đại diện, cosine, đầu vào không hợp lệ, hủy và duyệt thư mục con.
- `npm run build` và `cargo build --manifest-path desktop/src-tauri/Cargo.toml`: đạt.
- Đã chạy native UI/IPC/ONNX trên bộ thử 5 ảnh gồm ảnh mặt, bản sao trong thư mục con, ảnh trống và tệp ảnh hỏng: 5 mặt hợp lệ, 2 nhóm nhiều ảnh, 1 ảnh không có mặt, 1 ảnh lỗi. Đã kiểm tra mở xem ảnh nguồn, nhóm lại khi một ảnh nguồn tạm thời không còn ở đường dẫn cũ, loại và khôi phục mặt.

Đây là kiểm tra luồng hoạt động, chưa phải đánh giá độ chính xác danh tính trên bộ ảnh có nhãn.

## Tìm khuôn mặt

- Unit test kiểm tra lựa chọn rỗng dùng tất cả mặt hợp lệ, tìm theo bất kỳ mặt mẫu nào, chỉ trả mỗi ảnh một lần, thứ tự theo điểm cao nhất, biên ngưỡng, loại bản sao mẫu, đầu vào lỗi và hủy. Có kiểm tra thư viện tìm và nhóm thư mục giữ dữ liệu độc lập, không mất kết quả cũ khi quét lỗi/hủy.
- Frontend TypeScript/Vite, `cargo check` và build desktop đạt.
- Đã chạy native UI/IPC/ONNX với mẫu có 2 mặt và thư viện 5 ảnh: 5 mặt hợp lệ, 1 ảnh trống và 1 ảnh hỏng. Mức 0.50 trả 3 ảnh; mức 0.90 trả 2 bản sao mẫu. Kết quả dùng tất cả mặt bằng hợp kết quả tìm riêng từng mặt.
- Đã kiểm tra chọn mặt trên UI, khung mặt trong ảnh kết quả, bỏ bản sao mẫu, từ chối mã thư viện cũ và hủy quét giữ dữ liệu cũ. Tìm lại vẫn chạy sau khi tạm đổi tên ảnh nguồn trong bộ thử, xác nhận dùng dữ liệu trong phiên.

Các kiểm tra này xác nhận luồng hoạt động; chưa phải benchmark độ chính xác danh tính trên dữ liệu có nhãn.

## Baseline thư mục chung trước persistent library

Tài liệu `PROJECT_FLOW.vi.md` trước audit ghi baseline ngày 2026-12-08, luồng DINOv2 dựa `49812a5`: 73 test engine và 4 test Tauri đạt, 1 test Recycle Bin ignored; frontend build và browser smoke nguồn chung đạt. Browser smoke dùng Tauri giả lập, không thay native/accuracy evaluation. Đây là ghi nhận trước đợt persistent library, không phải kết quả test hiện tại; số 81 ở phần nhóm mặt thuộc đợt bổ sung sau đó.
