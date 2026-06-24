use askama::Template;
use axum::{
    Form, extract::State, response::{IntoResponse, Redirect, Sse, sse::Event, Html}
};
use serde::{Deserialize};
use tower_sessions::Session;
use tracing::info;

use crate::{AppState, yt_dlp::*};

use futures::stream::Stream;
use async_stream::stream;
use std::convert::Infallible;

#[derive(Deserialize)]
pub struct UploadForm {
    url: String,
}

pub async fn load_video(State(state): State<AppState>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {

    let s = stream! {
        info!("Started running");
        yield Ok(Event::default().data("Generating Video ID"));
        let vid_id = new_video_id(&state).await;
        yield Ok(Event::default().data(format!("VID_ID:{vid_id}")));
        yield Ok(Event::default().data("Downloading video"));
        download_video("https://www.tiktok.com/@jalalsamfit/video/7633110540717427990".to_string(), vid_id).await;
        yield Ok(Event::default().data("Preparing video images"));
        split_frames(vid_id).await;
        yield Ok(Event::default().data("Extracting audio"));
        extract_audio(vid_id).await;
        yield Ok(Event::default().data("Transcribing audio"));
        // yield Ok(Event::default().data("DONE"));

        let transcribed = transcribe_audio(vid_id).await;
        yield Ok(Event::default().data("DONE"));
    };

    Sse::new(s)
}