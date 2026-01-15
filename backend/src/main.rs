use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use rand::Rng;
use serde::Serialize;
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

type Hash = [u8; 32];
type ScoresMap = Arc<Mutex<HashMap<Hash, f32>>>;

static HASH_SCORES: OnceLock<ScoresMap> = OnceLock::new();

#[derive(Serialize)]
struct UploadResponse {
    score: f32,
    file_name: String,
    bytes_received: usize,
    char_count: usize,
    word_count: usize,
}

#[derive(Serialize)]
struct ErrorResponse {
    error: String,
}

#[tokio::main]
async fn main() {
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));

    let listener = match TcpListener::bind(addr).await {
        Ok(l) => {
            println!("Listening on {}", addr);
            l
        },
        Err(err) => {
            eprintln!("[Error] Unable to bind a TCP listener: {}", err);
            std::process::exit(1);
        }
    };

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

async fn upload(mut multipart: Multipart) -> Result<Json<UploadResponse>, (StatusCode, Json<ErrorResponse>)> {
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

        let text = String::from_utf8(data.to_vec()).map_err(|_| {(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Json(ErrorResponse {
                error: "Uploaded file is not valid UTF-8 text".into()
            })
        )})?;

        let char_count = text.chars().count();
        let word_count = text.split_whitespace().count();

        let hash = hash_content(&data);
        let mut scores = {
            let scores = get_scores_map();
            scores.lock().unwrap()
        };

        let score = scores.entry(hash)
            .or_insert_with(|| {
                println!("Saving new score...");
                generate_score()
            });

        let response = UploadResponse {
            score: *score,
            file_name,
            bytes_received: data.len(),
            char_count,
            word_count,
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

fn internal_error<E: std::fmt::Display>(message: &str) -> impl FnOnce(E) -> (StatusCode, Json<ErrorResponse>) {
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

fn get_scores_map() -> &'static ScoresMap {
    HASH_SCORES.get_or_init(|| {
        let map = HashMap::new();
        Arc::new(Mutex::new(map))
    })
}

#[allow(deprecated)]
fn generate_score() -> f32 {
    let mut rng = rand::thread_rng();
    let score = rng.gen_range(9000..=10000);    
    score as f32 / 100.0
}
