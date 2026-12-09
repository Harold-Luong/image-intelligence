# Đánh giá retrieval

> Hướng dẫn hiện hành, đối chiếu [metrics](../../src/retrieval_evaluation.rs), [runner multi-scale](../../examples/evaluate_multiscale.rs), [runner multi-reference](../../examples/evaluate_multireference.rs) và [benchmark](../../examples/benchmark_multireference.rs). Các số đo trước đây được bảo toàn trong [Retrieval results](../archive/RETRIEVAL_RESULTS.md) và [Cache handoff](../archive/CACHE_HANDOFF.md); không phải kết quả vừa chạy.

## Chọn dữ liệu và mục tiêu

Giữ ảnh gốc nguyên vẹn, tạo biến thể trong thư mục đánh giá riêng. Query nên ở ngoài collection để self-match không làm tăng điểm. Gán nhãn trước khi nhìn score; phân biệt “giống nội dung”, “cùng ảnh qua biến đổi” và “cùng nhân vật”. Có nhiều query, positive và negative, không chỉ một bản sao và một checkerboard.

| Trường hợp cần đánh giá | Bằng chứng hiện có |
| --- | --- |
| Bản sao byte, resize/upscale thường, một crop, brightness | Fixture tổng hợp tự động; chưa đại diện ảnh thực |
| AI-restored, chỉnh màu đa dạng, crop mạnh | Cần dataset có nhãn |
| Cùng nhân vật khác nền/trang phục/tư thế | Cần dataset có nhãn |
| Khác nhân vật cùng nền/trang phục/bố cục | Cần hard negatives có nhãn |
| Mặt nghiêng, che khuất, group photo, minh họa/anime, không có mặt | Cần đánh giá riêng detection và identity |

Có thể so threshold-only/combined ở 0.50/0.65/0.70/0.80/0.95 và Top-500 không threshold; đây là giá trị thử, không phải cutoffs đã được xác nhận. Tách tập hiệu chỉnh với held-out evaluation. Không đổi baseline query sau khi xem kết quả.

## Multi-scale runner

`labels.tsv` UTF-8 không header: `query_path<TAB>candidate_path<TAB>0|1`. Path tương đối theo thư mục chứa TSV, hoặc absolute. Dòng trống và `#` được bỏ qua. Phải gán nhãn đầy đủ mọi ứng viên cho từng query; nhãn thiếu/trùng/mâu thuẫn bị từ chối. Các khoảng phân cách dưới đây là TAB thật:

```text
queries/portrait.png	collection/full-body.png	1
queries/portrait.png	collection/unrelated.png	0
```

Từ root, thay đường dẫn bằng fixture của bạn:

```bash
cargo run --locked --release --example evaluate_multiscale -- /path/to/collection /path/to/labels.tsv 10 0.70
```

So sánh Global, Full-only, Weighted, Maximum và Balanced trên cùng collection/labels. Không lọc ứng viên trước bằng Global. Cache riêng `labels.embeddings.db` cạnh TSV. In per-query metrics và timing/counters; mAP ra stderr. Full-only giúp tách hiệu ứng letterbox khỏi center crop cũ.

## Multi-reference runner

`references.tsv`: `group_id<TAB>reference_path`, 1–20 mẫu/group. `labels.tsv`: `group_id<TAB>candidate_path<TAB>0|1`, relevance theo mục tiêu **cả tập mẫu**. Mỗi file tự làm gốc cho path tương đối.

```text
# references.tsv
character_a	queries/front.png
character_a	queries/side.png
```

```text
# labels.tsv
character_a	collection/variant.png	1
character_a	collection/unrelated.png	0
```

```bash
cargo run --locked --release --example evaluate_multireference -- /path/to/collection references.tsv labels.tsv 10 0.70 multiscale
cargo run --locked --release --example evaluate_multireference -- /path/to/collection references.tsv labels.tsv 10 0.70 global
```

Runner so mẫu đầu tiên với MAX/AVERAGE/CENTROID/HYBRID. Ranking đầy đủ trước khi metrics áp K/threshold. Ảnh bị bỏ qua, thiếu nhãn/trùng mẫu/thiếu view làm runner dừng, tránh thay đổi denominator. Cache `*.multireference.db` cạnh labels; mAP theo mode ra stderr.

## Công thức và đo thời gian

| Chỉ số | Quy tắc trong code |
| --- | --- |
| Precision@K | Số relevant trong top `min(K,N)` chia `min(K,N)` |
| Recall@K | Số relevant trong top K chia toàn bộ relevant đã gán nhãn |
| AP | Tổng precision tại các rank relevant chia toàn bộ relevant |
| mAP | Trung bình AP của các query/group |
| FPR/FNR | Theo threshold, độc lập Top-K; FPR là `NA` nếu không có negative; query không positive bị từ chối |

Các mode chạy tuần tự dùng chung cache; timing không phải cold độc lập. Chạy lại để phân biệt cold/warm, ghi profile, dataset, model SHA, cấu hình, máy và tải nền. Standard API không cung cấp mọi bộ đếm chi tiết: trường feature/scoring hoặc hit rate có thể `NA`; nhánh tương thích một mẫu có `similarity_ms/sort_ms = 0` do chưa đo riêng, không có nghĩa không tính toán.

Benchmark `cargo run --locked --release --example benchmark_multireference -- 50` sinh 50 ứng viên 160×240, 20 mẫu trong thư mục tạm, so 1/3/5/10/20 mẫu; SQLite riêng mỗi kích thước. Dùng đủ view/cross-view, Weighted bên trong, HYBRID bên ngoài, Top-20. `cold_regions` đã có Global library; `sqlite` tạo lại RAM; `ram` dùng RAM lượt trước. Thời gian inference callback gồm lazy load; feature gồm validation/cache/decode; total còn final checks và tạo response.

Hit rate tính theo yêu cầu view: `hits/(hits + new inference + identical-view reuse)`, không phải số ảnh. `raw_vector_bytes_upper_bound` là vector snapshot/RAM feature, không phải peak memory toàn tiến trình. Số đo lịch sử cho thấy fixture không chứng minh multi-scale/multi-reference tăng accuracy; một số scorers còn tăng false positives. Giữ cả kết quả bất lợi.

## Library và face cache

[Library guide](../storage/LIBRARY.md) và [Face cache](../storage/FACE_CACHE.md) mô tả benchmark tương ứng. Bộ sinh bản sao dùng kiểm tra membership/cache/SQLite và pagination; không đại diện inference của 50k–100k ảnh khác nội dung. Warm không inference vẫn có thể chậm vì I/O, hashing, SQLite hoặc artifact verification. Không suy luận SLA từ fixture nhỏ.

Chạy [testing](TESTING.md) để kiểm tra correctness. Chưa có labeled identity benchmark hay production-scale acceptance trong repository được audit; các con số accuracy upstream cũng không thay thế đánh giá ứng dụng này.
