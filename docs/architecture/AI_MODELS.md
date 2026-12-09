# AI models và tiền xử lý

> Đối chiếu source và SHA-256 file cục bộ ngày 2026-12-09. Đây là cấu hình implementation, không phải benchmark độ chính xác.

## File model

Các file dưới nằm trong `models/` ở root. [README](../../README.md) chứa lệnh tải và kiểm tra checksum dùng chung; không commit binary model.

| Model / filename | Byte cục bộ | SHA-256 |
| --- | ---: | --- |
| DINOv2 `dinov2-small.onnx` | 88.513.997 | `6266c3cd72db6953cecdcbfeab9422a9f783d96f1a4e296ba70ffbac43b54a18` |
| YuNet `face_detection_yunet_2026may.onnx` | 229.738 | `ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0` |
| SFace `face_recognition_sface_2021dec.onnx` | 38.696.353 | `0ba9fbfa01b5270c96627c4ef784da859931e02f04419c829e83484087c34e79` |

DINOv2 dùng [bản ONNX ở revision 08c606e…](https://huggingface.co/onnx-community/dinov2-small-ONNX/blob/08c606e3123472a388efa59181b677d428f69bbd/onnx/model.onnx). SHA cục bộ khớp checksum đã ghi trong README trước audit; truy cập metadata Hugging Face qua công cụ web trong lần này không thành công, nên chưa xác minh lại độc lập checksum upstream DINOv2.

Hash và kích thước hai model mặt khớp [Git LFS pointer YuNet](https://raw.githubusercontent.com/opencv/opencv_zoo/main/models/face_detection_yunet/face_detection_yunet_2026may.onnx) và [Git LFS pointer SFace](https://raw.githubusercontent.com/opencv/opencv_zoo/main/models/face_recognition_sface/face_recognition_sface_2021dec.onnx). Pointer là metadata, không phải binary dùng inference. Upstream mô tả [YuNet 2026may](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) có H/W động; không tự đổi sang model 2023mar hoặc INT8. URL OpenCV hiện dùng `main` và SHA cố định; chưa pin commit upstream trong đợt này.

## Hợp đồng DINOv2

Nguồn: [model.rs](../../src/model.rs), [preprocess.rs](../../src/preprocess.rs).

- `DinoV2::new` tạo ONNX session với 4 intra-op threads.
- Decode RGB, resize cạnh ngắn 256 bằng CatmullRom, cắt giữa 224×224. Legacy path không tự áp dụng EXIF orientation như face pipeline.
- Chuẩn hóa RGB/CHW bằng mean `[0.485, 0.456, 0.406]`, std `[0.229, 0.224, 0.225]` sau chia 255.
- Input `pixel_values`: `[1,3,224,224]`; output `last_hidden_state` phải `[1,257,384]`. Lấy CLS đầu tiên, kiểm tra norm hữu hạn/dương và chuẩn hóa L2.
- Các spatial view thêm vẫn tạo CLS 384 chiều; không dùng patch matching. Hình học/công thức chi tiết ở [multi-scale](../algorithms/MULTISCALE_RETRIEVAL.md).

## Hợp đồng YuNet

Nguồn: [yunet.rs](../../src/face_engine/yunet.rs), [processing.rs](../../src/face_engine/processing.rs).

Resize giữ tỷ lệ, không phóng to, Triangle, pad tới bội số 32. Tensor BGR/CHW Float32 `[1,3,H,W]`, pixel 0–255; không dùng ImageNet normalization. Giải mã `cls/obj/bbox/kps` ở stride 8/16/32, confidence `sqrt(clamp(cls,0,1) * clamp(obj,0,1))`; bbox và 5 landmarks được đổi về pixel ảnh nguồn.

Lọc threshold → stable sort theo confidence → giữ tối đa 5.000 candidate mỗi scale → local NMS. Multi-scale ghép các độ phân giải hiệu dụng khác nhau rồi global NMS; mặc định các scale 320/640/1280 tới `max_side`, cộng `max_side`. NMS mặc định 0.30. Cache trước NMS và coverage mô tả tại [Face cache](../storage/FACE_CACHE.md).

Desktop/library mặc định detection 0.60, phạm vi 0.30–0.95. CLI `detect` mặc định 0.7/640, `detect-multiscale` 0.5/1280; các lệnh recognition CLI dùng detector 0.65 trong [recognition.rs](../../src/face_engine/recognition.rs). Không đồng nhất các default này.

## Hợp đồng SFace và artifact

Nguồn: [alignment.rs](../../src/face_engine/alignment.rs), [sface.rs](../../src/face_engine/sface.rs), [thumbnail.rs](../../src/face_engine/thumbnail.rs).

Căn chỉnh 5 landmarks theo template thành RGB 112×112. SFace nhận RGB/CHW Float32 giá trị pixel thô, kiểm tra output 128 giá trị hữu hạn, chuẩn hóa L2; session dùng 4 intra-op threads. Vector thô chiếm 512 byte. Thumbnail 256×256, mở rộng bbox theo `FACE_EXPANSION = 1.5`, lấy từ ảnh nguồn. Face pipeline áp dụng EXIF orientation; cache version phải phân biệt quy tắc decode/alignment.

Cosine SFace nằm trong `[-1,1]`; tìm/nhóm bắt đầu 0.50, so sánh thủ công Desktop/CLI 0.363. Confidence YuNet và cosine SFace có ý nghĩa khác nhau; không phải xác suất cùng người. Chưa có kho mẫu có nhãn, tracking hoặc phép đánh giá danh tính trên tập mục tiêu. ID mặt hiển thị theo phiên không phải identity ID.

CLI trực tiếp dùng các hằng model path tương đối; chạy từ root repository. Desktop model/data resolution và giới hạn đóng gói xem [project flow](PROJECT_FLOW.md).
