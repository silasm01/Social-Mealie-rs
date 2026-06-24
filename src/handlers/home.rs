use askama::Template;
use axum::{extract::State, response::{Html, IntoResponse, Redirect}};
use sqlx::Row;
use tower_sessions::Session;
use tracing::info;

use crate::AppState;

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    user_name: String,
}

#[axum::debug_handler]
pub async fn home(session: Session, State(state): State<AppState>) -> impl IntoResponse {
    info!("User connected");

    let user_id: Option<i64> = session.get("user_id").await.unwrap_or(None);

    match user_id {
        Some(id) => {
            let user = sqlx::query("SELECT username FROM users WHERE id = ?")
                .bind(id)
                .fetch_optional(&state.db)
                .await
                .unwrap();

            match user {
                Some(row) => Html(
                    IndexPage {
                        user_name: row.get::<String, _>("username"),
                    }
                    .render()
                    .unwrap(),
                )
                .into_response(),
                None => Redirect::to("/login").into_response(),
            }
        }

        None => Redirect::to("/login").into_response(),
    }
}
