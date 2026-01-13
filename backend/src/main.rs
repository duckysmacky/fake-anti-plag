use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::net::TcpListener;
use axum::{
    extract::Multipart,
    http::StatusCode,
    routing::post,
    Router,
};
use sha2::{Sha256, Digest};
use rand::Rng;

type Hash = [u8; 32];
type ScoresMap = Arc<Mutex<HashMap<Hash, f32>>>;

static HASH_SCORES: OnceLock<ScoresMap> = OnceLock::new();

#[tokio::main]
async fn main() {
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    let listener = TcpListener::bind(addr).await.unwrap();
    println!("Listening on {}", addr);

    let app = Router::new()
        .route("/upload", post(upload));

    axum::serve(listener, app).await.unwrap();
}

async fn upload(mut multipart: Multipart) -> Result<String, (StatusCode, String)> {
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

        println!("Received upload: '{}', {} bytes", file_name, data.len());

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

        return Ok(format!("Originality score: {}", score));
    }

    Err((StatusCode::BAD_REQUEST, "No file field found".into()))
}

fn internal_error<E: std::fmt::Display>(message: &str) -> impl FnOnce(E) -> (StatusCode, String) {
    move |err| {
        eprintln!("{message}: {err}");
        (StatusCode::INTERNAL_SERVER_ERROR, message.to_string())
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
