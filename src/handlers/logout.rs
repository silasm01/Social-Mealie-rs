use axum::{response::{IntoResponse, Redirect}};
use tower_sessions::Session;
use tracing::info;

pub async fn logout(session: Session) -> impl IntoResponse {
    info!("Logging out");

    match session.flush().await {
        Ok(_) => info!("Session flushed"),
        Err(e) => info!("Session flush failed: {:?}", e),
    }

    session.save().await.unwrap();

    Redirect::to("/login").into_response()
}