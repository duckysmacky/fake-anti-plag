use serde::Serialize;

#[derive(Serialize)]
pub struct UploadResponse {
    pub file_name: String,
    pub score: f32,
    pub char_count: usize,
    pub word_count: usize,
    pub bytes_received: usize,
}

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: String,
}
