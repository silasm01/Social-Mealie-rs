use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    Form, extract::State, response::{IntoResponse, Redirect}
};
use password_hash::SaltString;
use rand::rngs::OsRng;
use serde::{Deserialize};
use sqlx::Row;
use tower_sessions::Session;
use tracing::info;

use crate::AppState;

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
}

pub async fn login_post(
    session: Session,
    State(state): State<AppState>,
    Form(form): Form<LoginForm>,
) -> impl IntoResponse {
    let user = match sqlx::query(
        r#"
            SELECT * FROM users WHERE username = ?
        "#,
    )
    .bind(form.username)
    .fetch_one(&state.db)
    .await
    {
        Ok(user) => user,
        Err(_) => {
            session.insert("flash_error", "Invalid name or PIN").await.unwrap();
            info!("WRONG");


            return Redirect::to("/login").into_response()
        }
    };

    let t: String = user.get("password_hash");

    let password_hash = PasswordHash::new(&t).unwrap();
    let is_match = Argon2::default()
        .verify_password(form.password.as_bytes(), &password_hash)
        .is_ok();

    if is_match {
        let user_id: i32 = user.get("id");
        session.insert("user_id", user_id).await.unwrap();

        info!("Signed in Succesfully");

        return Redirect::to("/").into_response()
    } else {
        info!("WRONG");
        session.insert("flash_error", "Invalid name or PIN").await.unwrap();

        Redirect::to("/login").into_response()
    }
}

pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);

    let argon2 = Argon2::default();

    let password_hash = argon2
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string();

    password_hash
}
