#![warn(unused_extern_crates)]

mod db;
mod handlers;
mod routes;

use serde::{Serialize, Deserialize};
use tower_http::services::ServeDir;
use tower_sessions::{SessionManagerLayer};
use tower_sessions_sqlx_store::{SqliteStore, sqlx::SqlitePool};

use db::setup;

mod yt_dlp;
use yt_dlp::download_video;

use crate::yt_dlp::{extract_audio, generate_recipe, new_video_id, split_frames, transcribe_audio, upload_recipe};

#[derive(Clone)]
struct AppState {
    db: SqlitePool,
}

#[derive(Debug, Deserialize, Serialize)]
struct ExtractedRecipe {
    name: String,
    description: String,
    thumbnail: u32,
    ingredients: Vec<String>,
    steps: Vec<ExtractedStep>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ExtractedStep {
    text: String,
    /// Frame number from the source video, if this step should show an image. None = no image.
    image_frame: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct AssetUploadResponse {
    #[serde(rename = "fileName")]
    file_name: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    let pool = SqlitePool::connect("sqlite://memory.db").await.unwrap();

    let store = SqliteStore::new(pool);
    store.migrate().await.unwrap();

    let session_layer = SessionManagerLayer::new(store).with_secure(false); // true i production (HTTPS)

    let dbpool = SqlitePool::connect("sqlite://app.db").await.unwrap();

    let state = AppState { db: dbpool };

    setup(&state).await;

    // let vid_id = new_video_id(&state).await;
    // download_video("https://www.tiktok.com/@jalalsamfit/video/7633110540717427990".to_string(), vid_id);
    // split_frames(vid_id);
    // extract_audio(vid_id);
    // let transcribed = transcribe_audio(vid_id).await;
    // let generated = generate_recipe(transcribed, vid_id).await;
    // let json_generated: ExtractedRecipe = serde_json::from_str(&generated).unwrap();

    // upload_recipe(json_generated, vid_id).await;

    let app = routes::create_router()
        .with_state(state)
        .nest_service("/static", ServeDir::new("static"))
        .layer(session_layer);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .unwrap();

    axum::serve(listener, app).await.unwrap();
}
