use std::io::Read;
use std::net::SocketAddr;
use std::path::Path;
use rand::Rng;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;
use tower_http::cors::{Any, CorsLayer};
use axum::{
    extract::Multipart,
    http::StatusCode,
    response::Json,
    routing::post,
    Router,
};
use dto::{UploadResponse, ErrorResponse};

mod dto;
mod db;

pub type Hash = [u8; 32];
type APIError = (StatusCode, Json<ErrorResponse>);

#[derive(Clone)]
struct UploadInfo {
    file_name: String,
    score: f32,
    char_count: usize,
    word_count: usize,
}

impl UploadInfo {
    pub fn new(file_name: String, text: String) -> Self {
        UploadInfo {
            file_name,
            score: generate_score(),
            char_count: text.chars().count(),
            word_count: text.split_whitespace().count(),
        }
    }
}

#[tokio::main]
async fn main() {
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));

    let listener = TcpListener::bind(addr).await.unwrap_or_else(|err| {
        eprintln!("[Error] Unable to bind a TCP listener: {}", err);
        std::process::exit(1);
    });
    println!("Listening on {}", addr);

    let app = Router::new()
        .route("/upload", post(upload))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );

    if let Err(err) = axum::serve(listener, app).await {
        eprintln!("[Error] Unable to start server: {}", err);
    }
}

async fn upload(mut multipart: Multipart) -> Result<Json<UploadResponse>, APIError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(internal_error("Failed to read multipart field"))?
    {
        let file_name = field.file_name()
            .map(ToOwned::to_owned)
            .unwrap_or_default();

        let data = field
            .bytes().await
            .map_err(internal_error("Failed to read file bytes"))?;

        println!("Received file '{}': {} bytes", file_name, data.len());

        let hash = hash_content(&data);

        let upload_info = match db::get_upload(&hash) {
            Some(info) => info,
            None => {
                let text = extract_text(&file_name, &data)?;

                let upload_info = UploadInfo::new(file_name, text);

                db::save_upload(hash, upload_info.clone());
                upload_info
            }
        };

        let response = UploadResponse {
            score: upload_info.score,
            file_name: upload_info.file_name,
            char_count: upload_info.char_count,
            word_count: upload_info.word_count,
            bytes_received: data.len(),
        };

        return Ok(Json(response));
    }

    Err((
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse {
            error: "No file field found".into()
        }),
    ))
}

fn extract_text(file_name: &str, data: &[u8]) -> Result<String, APIError> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match extension.as_str() {
        "txt" | "" => String::from_utf8(data.to_vec()).map_err(|_| {
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(ErrorResponse {
                    error: "Uploaded file is not valid UTF-8 text".into(),
                }),
            )
        }),
        "pdf" => pdf_extract::extract_text_from_mem(data).map_err(|err| {
            eprintln!("[Internal Error] Failed to extract PDF text: {err}");
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(ErrorResponse {
                    error: "Failed to extract text from PDF".into(),
                }),
            )
        }),
        "docx" => extract_docx_text(data),
        _ => Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Json(ErrorResponse {
                error: "Unsupported file type. Upload .txt, .pdf, or .docx.".into(),
            }),
        )),
    }
}

fn extract_docx_text(data: &[u8]) -> Result<String, APIError> {
    let cursor = std::io::Cursor::new(data);
    let mut zip = zip::ZipArchive::new(cursor).map_err(|err| {
        eprintln!("[Internal Error] Failed to read DOCX zip: {err}");
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Json(ErrorResponse {
                error: "Failed to read DOCX file".into(),
            }),
        )
    })?;

    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .and_then(|mut file| Ok(file.read_to_string(&mut xml)?))
        .map_err(|err| {
            eprintln!("[Internal Error] Failed to read DOCX document.xml: {err}");
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(ErrorResponse {
                    error: "Failed to extract DOCX content".into(),
                }),
            )
        })?;

    let mut reader = quick_xml::Reader::from_str(&xml);
    reader.trim_text(true);
    let mut buf = Vec::new();
    let mut text = String::new();
    let mut in_text = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(event)) => {
                in_text = event.name().as_ref().ends_with(b":t") || event.name().as_ref() == b"t";
            }
            Ok(quick_xml::events::Event::End(_)) => {
                in_text = false;
            }
            Ok(quick_xml::events::Event::Text(event)) if in_text => {
                let chunk = event.unescape().map_err(|err| {
                    eprintln!("[Internal Error] Failed to decode DOCX text: {err}");
                    (
                        StatusCode::UNSUPPORTED_MEDIA_TYPE,
                        Json(ErrorResponse {
                            error: "Failed to extract DOCX text".into(),
                        }),
                    )
                })?;
                text.push_str(&chunk);
                text.push(' ');
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(err) => {
                eprintln!("[Internal Error] Failed to parse DOCX XML: {err}");
                return Err((
                    StatusCode::UNSUPPORTED_MEDIA_TYPE,
                    Json(ErrorResponse {
                        error: "Failed to parse DOCX content".into(),
                    }),
                ));
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(text)
}

fn internal_error<E: std::fmt::Display>(message: &str) -> impl FnOnce(E) -> APIError {
    move |err| {
        eprintln!("[Internal Error] {message}: {err}");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: message.to_string(),
            }),
        )
    }
}

fn hash_content(bytes: &[u8]) -> Hash {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

#[allow(deprecated)]
fn generate_score() -> f32 {
    let mut rng = rand::thread_rng();
    let score = rng.gen_range(9000..=10000);
    score as f32 / 100.0
}
