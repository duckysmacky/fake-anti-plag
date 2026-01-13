use axum::{
    extract::Multipart,
    http::StatusCode,
    routing::{get, post},
    Router,
};
use std::net::SocketAddr;
use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    let listener = TcpListener::bind(addr).await.unwrap();
    println!("Listening on {}", addr);

    let app = Router::new()
        .route("/", get(root))
        .route("/upload", post(upload));

    axum::serve(listener, app).await.unwrap();
}

async fn root() -> &'static str {
    "Hello from Axum!"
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
        return Ok(format!("Received {} bytes from {}", data.len(), file_name));
    }

    Err((StatusCode::BAD_REQUEST, "No file field found".into()))
}

fn internal_error<E: std::fmt::Display>(message: &str) -> impl FnOnce(E) -> (StatusCode, String) {
    move |err| {
        eprintln!("{message}: {err}");
        (StatusCode::INTERNAL_SERVER_ERROR, message.to_string())
    }
}
