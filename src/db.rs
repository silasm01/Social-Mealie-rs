use crate::{AppState, handlers::login_post::hash_password};

pub async fn setup(state: &AppState) {
    let pool = &state.db;

    sqlx::query(
    r#"
        CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL
        )
        "#
    )
    .execute(pool)
    .await
    .unwrap();

    let exists = sqlx::query(
        "SELECT id FROM users WHERE username = ?"
    )
    .bind("admin")
    .fetch_optional(pool)
    .await
    .unwrap();

    if exists.is_none() {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO users ( username, password_hash )
                VALUES (?, ?)
            "#
        )
        .bind("admin")
        .bind(hash_password("1234"))
        .execute(pool)
        .await
        .unwrap();
    }

    sqlx::query(
    r#"
        CREATE TABLE IF NOT EXISTS videos (
            id INTEGER PRIMARY KEY AUTOINCREMENT
        )
        "#
    )
    .execute(pool)
    .await
    .unwrap();
}