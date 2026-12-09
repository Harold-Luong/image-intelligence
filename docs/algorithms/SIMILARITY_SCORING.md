# Tính điểm, fusion và phân nhóm

> Đối chiếu implementation ngày 2026-12-09. Các trọng số/ngưỡng là mặc định kỹ thuật, chưa được hiệu chỉnh trên dữ liệu có nhãn đại diện.

## Cosine và xếp hạng

Với vector L2-normalized, cosine là `sum(a[i] * b[i])`. DINOv2 có 384 chiều, SFace có 128 chiều. Ranking kiểm tra đầu vào, clamp điểm vào `[-1,1]`, lọc ngưỡng bao gồm biên, sắp điểm giảm dần rồi theo full path khi hòa điểm, cuối cùng áp dụng Top-K. Màn visual retrieval hỗ trợ threshold-only, Top-K-only và kết hợp.

Điểm 0.85 không có nghĩa giống 85%; điểm làm tròn 1.0000 không chứng minh hai file giống byte. Từng ứng viên được so độc lập: nếu B–A=0.90, B–C=0.85 và A–C=0.60 thì query B ở 0.80 vẫn trả cả A/C. Không áp quy tắc nhóm vào retrieval.

Nguồn: [image_retrieval.rs](../../src/image_retrieval.rs), [SFace cosine](../../src/face_engine/sface.rs). Visual exact scoring có chi phí `O(N × 384)` cho một mẫu Global; sắp xếp `O(M log M)` với M kết quả qua ngưỡng. Chưa có ANN hoặc Top-K heap thay full sort.

## Fusion nhiều ảnh mẫu DINOv2

Nguồn: [reference_fusion.rs](../../src/reference_fusion.rs), [multireference_retrieval.rs](../../src/multireference_retrieval.rs), [tests](../../src/multireference_retrieval/tests.rs).

Với các điểm từng cặp mẫu–ứng viên `s1…sm`:

| Fusion | Công thức |
| --- | --- |
| MAX | `max(s1…sm)` |
| AVERAGE | `sum(s1…sm)/m`, mỗi mẫu hợp lệ góp bằng nhau |
| CENTROID | Cosine giữa Global ứng viên và trung bình Global các mẫu sau chuẩn hóa L2 |
| HYBRID | Mặc định `0.50 × MAX + 0.30 × AVERAGE + 0.20 × CENTROID` |

Trọng số Hybrid hữu hạn, không âm, tổng lớn hơn 0; được chuẩn hóa trước tính điểm. Ví dụ điểm `0.92/0.65/0.71`, centroid `0.81`: MAX=0.92, AVERAGE=0.76, HYBRID=0.85. Ví dụ này có unit test, không phải số đo model.

Nếu norm trung bình ≤ `1e-6`, CENTROID không khả dụng. HYBRID bỏ thành phần này và chuẩn hóa lại Max/Average; báo lỗi nếu trọng số còn lại đều 0. MAX/AVERAGE vẫn dùng được. CENTROID và AVERAGE trên Global có cùng thứ tự lý thuyết với centroid khác 0 nhưng thang điểm khác.

Mẫu trùng path/hash không góp thêm trọng số; lỗi mẫu được báo và bỏ qua, không còn mẫu hợp lệ thì lỗi. Sau lọc chỉ còn một mẫu thì gọi pipeline single-reference để giữ nguyên điểm, thứ tự và threshold/Top-K. Không ép fusion thay đổi kết quả một mẫu. Centroid luôn từ Global, kể cả khi bật nhiều vùng.

Tính [điểm multi-scale](MULTISCALE_RETRIEVAL.md) cho mỗi cặp mẫu–ứng viên **trước**, rồi fusion giữa các mẫu. Maximum Similarity nhiều vùng khác MAX nhiều mẫu. Không gộp các crop thành một embedding duy nhất. Ngưỡng lọc áp lên điểm cuối.

## Phân nhóm ảnh và mặt

Nguồn: [folder_scan.rs](../../src/folder_scan.rs), [face_engine/folder.rs](../../src/face_engine/folder.rs).

1. Duyệt ảnh theo đường dẫn đã sắp xếp, mặt theo thứ tự detection.
2. Với mỗi nhóm, tính điểm nhỏ nhất giữa phần tử mới và mọi thành viên.
3. Chỉ nhận nhóm có mọi cặp đạt ngưỡng; nếu nhiều nhóm phù hợp, chọn nhóm có điểm nhỏ nhất cao nhất.
4. Không có nhóm phù hợp thì tạo nhóm mới.

Đây là greedy all-pairs threshold, không phải K-means/DBSCAN; có thể phụ thuộc thứ tự. A–B và B–C đạt không đủ để gộp cả ba nếu A–C không đạt. Chi phí so sánh có thể bậc hai.

Nhóm ảnh dùng ảnh được gán đầu tiên làm reference; nhóm mặt chọn medoid, thành viên có tổng cosine với các thành viên khác cao nhất. Average/minimum chỉ tính các cặp khác nhau, singleton không có hai chỉ số này. Ma trận nhóm ảnh chỉ trả với nhóm ≤30 ảnh. Ma trận face session tối đa 2.000² Float32, khoảng 16 MB dữ liệu thô, được tái sử dụng khi đổi ngưỡng/loại mặt.

Mặc định nhóm ảnh 0.80 và nhóm mặt 0.50. Các mức 0.95/0.80/0.60 trong hướng dẫn cũ chỉ là gợi ý thử cho visual grouping, không phải ngưỡng đã được đánh giá. Không tự di chuyển file hoặc gán danh tính từ các nhóm.

## Tìm mặt trong thư viện

[search.rs](../../src/face_engine/search.rs) so các mặt mẫu hợp lệ với mặt thư viện; lựa chọn rỗng dùng tất cả mặt mẫu. Một ảnh đạt nếu ít nhất một cặp đạt ngưỡng; điểm ảnh là maximum của các cặp, mỗi path trả một lần. Không yêu cầu tất cả người trong mẫu cùng xuất hiện. Đây là một ảnh mẫu có nhiều mặt; chưa phải ngân hàng nhiều ảnh mẫu cho một identity.
