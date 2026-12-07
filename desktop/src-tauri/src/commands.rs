use crate::operation_state::OperationState;
use dinov2_engine::{DinoV2, cosine_similarity};
use std::path::PathBuf;

#[tauri::command]
pub async fn compare_images(
    operations: tauri::State<'_, OperationState>,
    image_a: String,
    image_b: String,
) -> Result<f32, String> {
    let operation = operations.begin()?;
    tauri::async_runtime::spawn_blocking(move || {
        let _operation = operation;
        let model_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../models/dinov2-small.onnx");

        let mut model = DinoV2::new(model_path).map_err(|e| e.to_string())?;

        let embedding_a = model.embed(&image_a).map_err(|e| e.to_string())?;

        let embedding_b = model.embed(&image_b).map_err(|e| e.to_string())?;

        let score = cosine_similarity(&embedding_a, &embedding_b);

        Ok(score.clamp(-1.0, 1.0))
    })
    .await
    .map_err(|e| e.to_string())?
}
