use std::path::PathBuf;

use axum::{body::Body, extract::Query, response::IntoResponse};
use reqwest::{StatusCode, header};
use serde::Deserialize;
use tokio_util::io::ReaderStream;
use tower_sessions::Session;
use tracing::info;

#[derive(Deserialize)]
pub struct QueryParams {
    id: u32,
    name: String
}

pub async fn get_image(
    Query(QueryParams { id, name }): Query<QueryParams>
) -> impl IntoResponse {
    let path = format!("frames/{id}/{name}");
    let path_buf = PathBuf::from(&path);
    let filename = match path_buf.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => return Err((StatusCode::BAD_REQUEST, "File name couldn't be determined".to_string()))
    };
    let file = match tokio::fs::File::open(path.clone()).await {
        Ok(file) => file,
        Err(err) => return Err((StatusCode::NOT_FOUND, format!("File not found: {}", err)))
    };
    let content_type = match mime_guess::from_path(&path).first_raw() {
        Some(mime) => mime,
        None => return Err((StatusCode::BAD_REQUEST, "MIME Type couldn't be determined".to_string()))
    };

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_str(content_type).unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream")),
    );
    let cd = format!("attachment; filename=\"{}\"", filename);
    headers.insert(
        header::CONTENT_DISPOSITION,
        header::HeaderValue::from_str(&cd).unwrap_or_else(|_| header::HeaderValue::from_static("attachment")),
    );

    Ok((headers, body))
}