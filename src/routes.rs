use axum::{Router, routing::{get, post}};

use crate::{AppState, handlers};

pub fn create_router() -> Router<AppState> {
    Router::new()
        .route("/", get(handlers::home::home))
        .route("/login", get(handlers::login::login))
        .route("/login", post(handlers::login_post::login_post))
        .route("/logout", get(handlers::logout::logout))
        .route("/upload/start", get(handlers::start_upload::load_video))
        .route("/frames", get(handlers::frames::get_image))
}