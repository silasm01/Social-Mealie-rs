use askama::Template;
use axum::response::{Html, IntoResponse, Redirect};
use tower_sessions::Session;
use tracing::info;

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    error: Option<String>
}

pub async fn login(session: Session) -> impl IntoResponse {
    info!("Login Page");

    let user_id: Option<i64> = session.get("user_id").await.unwrap_or(None);

    let error = session.remove::<String>("flash_error").await.unwrap();

    info!(error);

    match user_id {
        None => Html(
            LoginPage {
                error: error
            }
            .render()
            .unwrap(),
        )
        .into_response(),
        Some(_) => Redirect::to("/").into_response(),
    }
}
