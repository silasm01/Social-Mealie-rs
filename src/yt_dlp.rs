use std::{collections::HashMap, fs, process::Command};

use crate::{AppState, AssetUploadResponse, ExtractedRecipe};
use std::fs::create_dir;

use ab_glyph::FontRef;
use async_openai::{
    Client,
    config::OpenAIConfig,
    types::audio::{AudioResponseFormat, CreateTranscriptionRequestArgs, TimestampGranularity},
};

use axum::response::{sse::{Event,Sse}};
use base64::{Engine, engine::general_purpose};

use imageproc::rect::Rect;
use reqwest::{self};

use ab_glyph::PxScale;
use image::Rgba;
use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut};
use futures::stream::Stream;
use async_stream::stream;
use std::convert::Infallible;

// pub async fn load_video(state: AppState) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
//     let s = stream! {
//         yield Ok(Event::default().data("Generating Video ID"));
//         let vid_id = new_video_id(&state).await;
//         yield Ok(Event::default().data("Downloading video"));
//         download_video("https://www.tiktok.com/@jalalsamfit/video/7633110540717427990".to_string(), vid_id);
//         yield Ok(Event::default().data("Preparing video images"));
//         split_frames(vid_id);
//         yield Ok(Event::default().data("Extracting audio"));
//         extract_audio(vid_id);
//         yield Ok(Event::default().data("Transcribing audio"));
//         let transcribed = transcribe_audio(vid_id).await;
//         yield Ok(Event::default().data("Done"));
//     };

//     Sse::new(s)
// }

pub async fn new_video_id(state: &AppState) -> usize {
    let test = sqlx::query(
        r#"
            INSERT INTO videos DEFAULT VALUES
        "#,
    )
    .execute(&state.db)
    .await
    .unwrap();

    let id = test.last_insert_rowid();

    let dir = format!("frames/{id}");

    create_dir(dir).unwrap();

    id as usize
}

pub async fn download_video(link: String, vid_id: usize) {
    tokio::task::spawn_blocking(move || {
    let output = format!("videos/{vid_id}.mp4");

    let output = Command::new("yt-dlp")
        .arg("-f")
        .arg("bestvideo+bestaudio/best")
        // Prevents overwriting files with identical titles
        .arg("--no-overwrites")
        // Output template: Saves as "Title [VideoID].ext"
        .arg("-o")
        .arg(output)
        .arg("--write-description")
        // Pass the target link
        .arg(link)
        .output();

    let err = match output {
        Ok(res) => {
            println!("{:?}", res);
            if res.status.success() {
                let stdout = String::from_utf8_lossy(&res.stdout);
                println!("Download completed successfully!\n{}", stdout);
                Ok(())
            } else {
                let stderr = String::from_utf8_lossy(&res.stderr);
                Err(format!("yt-dlp failed with error:\n{}", stderr))
            }
        }
        Err(e) => Err(format!("Failed to execute yt-dlp process: {}", e)),
    };

    println!("{:?}", err);
}).await.unwrap();
}

pub async fn split_frames(vid_id: usize) {
    tokio::task::spawn_blocking(move || {
    let output_path = format!("frames/{vid_id}/frame_%d.png");

    let file = format!("videos/{vid_id}.mp4");

    let output = Command::new("ffmpeg")
        .args([
            "-i",
            &file,
            "-vf",
            "fps=1",      // Extract exactly 1 frame per second
            &output_path, // Output filename template
        ])
        .output()
        .expect("Failed to execute FFmpeg command");

    if output.status.success() {
        println!("Frames extracted successfully!");
    } else {
        eprintln!("Error: {}", String::from_utf8_lossy(&output.stderr));
    }

    let frame_count = fs::read_dir(format!("frames/{vid_id}")).unwrap().count();

    println!("Beginning resize");

    for i in 0..frame_count {
        let frame_number = i + 1;
        let path = format!("frames/{}/frame_{}.png", vid_id, frame_number);

        let img = image::open(&path).unwrap().to_rgba8();
        resize_for_openai(img, MAX_LONG_SIDE);
    }

    println!("Finished resize");
    }).await.unwrap();
}

pub async fn extract_audio(vid_id: usize) {
    tokio::task::spawn_blocking(move || {
    let audio_path = format!("audio/{vid_id}.mp3");

    let file = format!("videos/{vid_id}.mp4");

    Command::new("ffmpeg")
        .args([
            "-i",
            &file,
            "-vn", // Disable video recording
            "-acodec",
            "libmp3lame", // Encode to MP3 format
            "-q:a",
            "2",         // Set high variable bitrate quality
            &audio_path, // Your variable output path
        ])
        .output()
        .expect("Failed to execute FFmpeg command");
        }).await.unwrap();
}

pub async fn transcribe_audio(vid_id: usize) -> String {
    let audio_path = format!("audio/{vid_id}.mp3");

    let api_key = std::env::var("OPENAI_KEY").unwrap();

    let config = OpenAIConfig::new().with_api_key(api_key);

    let client = Client::with_config(config);

    let request = CreateTranscriptionRequestArgs::default()
        .file(audio_path)
        .model("whisper-1")
        .response_format(AudioResponseFormat::VerboseJson)
        .timestamp_granularities(vec![
            TimestampGranularity::Word,
            TimestampGranularity::Segment,
        ])
        .build()
        .unwrap();

    let response = client
        .audio()
        .transcription()
        .create_verbose_json(request)
        .await
        .unwrap();

    let mut segmented = "".to_string();

    for segment in response.segments.unwrap() {
        segmented += &format!("{} - {}: '{}' ", segment.start, segment.end, segment.text);
    }

    println!("{:?}", segmented);
    segmented
}

use gemini_rust::Gemini;
use serde_json::json;

// --- KEEP YOUR EXISTING RESIZE & TIMESTAMP HELPER FUNCTIONS INTACT ---
const MAX_LONG_SIDE: u32 = 1024;
const SECONDS_PER_FRAME: f64 = 1.0;

fn resize_for_openai(img: image::RgbaImage, max_long_side: u32) -> image::RgbaImage {
    let (w, h) = (img.width(), img.height());
    let long_side = w.max(h);
    if long_side <= max_long_side {
        return img;
    }
    let scale = max_long_side as f64 / long_side as f64;
    let new_w = (w as f64 * scale).floor() as u32;
    let new_h = (h as f64 * scale).floor() as u32;
    image::imageops::resize(&img, new_w, new_h, image::imageops::FilterType::Lanczos3)
}

const OUTPUT_LANGUAGE: &str = "English";

pub async fn generate_recipe(
    // description: &str,
    transcription: String,
    vid_id: usize,
    // output_language: &str,
) -> String {
    // Model::Gemini3Flash
    let api_key = std::env::var("GEMINI_KEY").unwrap();
    let client = Gemini::pro(api_key).unwrap(); // Defaults to gemini-2.5-flash
    // let client = Gemini::with_model(api_key, Model::Custom("models/gemini-3.5-flash".to_string())).unwrap();
    // Initialize Gemini parts array
    // let mut parts: Vec<Part> = Vec::new();

    let description = fs::read_to_string(format!("videos/{vid_id}.description")).unwrap();

    // 1. Construct prompt text part
    let prompt_text = format!(
        r#"You are a recipe extraction system. Convert the provided video data into a structured recipe object.

## INPUTS

**Video description:**
{description}

**Audio transcription:**
{transcription}

**Images:** Provided inline. Each image has a label burned into its top-left
corner showing its identity, e.g. "FRAME 7 (0:42)". When referencing a frame,
always use the number from its burned-in label — never infer it from the
image's position in the list. Use the images both to add visual detail to
step text (browning, doneness, texture, technique) and to decide which frame
best illustrates each step.

## IMAGE SELECTION RULES
- Only set "image_frame" on a step if the visual adds information the text cannot convey (e.g. correct browning level, dough consistency, fold technique).
- Aim to attach an image to roughly half the steps — prefer steps with visual doneness cues, technique, or texture over purely verbal steps.
- At most one frame per step.
- Never invent a frame number that wasn't provided.

## STRICT CONSTRAINTS
- Do NOT invent ingredients, quantities, times, or steps not present in the inputs.
- If a quantity or time is unspecified, omit it — do not guess.
- Language: {OUTPUT_LANGUAGE}"#
    );

    let mut builder = client.generate_content().with_user_message(prompt_text);

    // parts.push(Part::Text(prompt_text));

    // 2. Setup image rendering assets
    let font_bytes = fs::read("C:\\Windows\\Fonts\\arialbd.ttf").unwrap();
    let font = FontRef::try_from_slice(&font_bytes).unwrap();
    let frame_count = fs::read_dir(format!("frames/{vid_id}")).unwrap().count();

    // 3. Process video frames and attach as Parts
    for i in 0..frame_count {
        let frame_number = i + 1;
        let path = format!("frames/{}/frame_{}.png", vid_id, frame_number);

        let mut img = image::open(&path).unwrap().to_rgba8();
        // let mut img = resize_for_openai(img, MAX_LONG_SIDE);

        let timestamp_seconds = frame_number as f64 * SECONDS_PER_FRAME;
        let label = format!(
            "FRAME {frame_number} ({})",
            format_timestamp(timestamp_seconds)
        );

        let scale = PxScale::from(28.0);
        let box_width = (label.len() as u32 * 16).min(img.width());

        draw_filled_rect_mut(
            &mut img,
            Rect::at(0, 0).of_size(box_width, 36),
            Rgba([0, 0, 0, 200]),
        );
        draw_text_mut(
            &mut img,
            Rgba([255, 255, 0, 255]),
            6,
            4,
            scale,
            &font,
            &label,
        );

        let mut buf: Vec<u8> = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .unwrap();

        let b64 = general_purpose::STANDARD.encode(&buf);

        // native method accepts base64 data and mime_type strings directly
        builder = builder.with_inline_data(b64, "image/png");
    }

    // Define the root structural object schema
    let recipe_schema_json = serde_json::json!({
        "type": "OBJECT",
        "properties": {
            "name": { "type": "STRING" },
            "description": { "type": "STRING" },
            "thumbnail" : {"type": "INTEGER", "nullable": false},
            "ingredients": {
                "type": "ARRAY",
                "items": { "type": "STRING" }
            },
            "steps": {
                "type": "ARRAY",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "text": { "type": "STRING" },
                        "image_frame": { "type": "INTEGER", "nullable": true }
                    },
                    "required": ["text", "image_frame"]
                }
            }
        },
        "required": ["name", "description", "ingredients", "steps"]
    });

    let token_estimate = builder
        .clone()
        .with_response_mime_type("application/json")
        .with_response_schema(serde_json::from_value(recipe_schema_json.clone()).unwrap())
        .count_tokens()
        .await
        .unwrap();

    println!("Estimated tokens: {:?}", token_estimate);

    let response = builder
        .with_response_mime_type("application/json")
        .with_response_schema(serde_json::from_value(recipe_schema_json).unwrap())
        // .count_tokens()
        // .with_thoughts_included(true)
        // .with_dynamic_thinking()
        // .with_thinking_budget(2048)
        .execute()
        .await
        .unwrap();

    println!("Thoughts: {:?}", response.text_with_thoughts());
    println!("Used tokens: {}", response.clone().usage_metadata.unwrap().total_token_count.unwrap());
    response.text()
}

fn format_timestamp(seconds: f64) -> String {
    let total_secs = seconds.round() as u64;
    let minutes = total_secs / 60;
    let secs = total_secs % 60;
    format!("{minutes}:{secs:02}")
}

pub async fn upload_recipe(recipe: ExtractedRecipe, vid_id: usize) {
    let base_url = "https://mealie.silasm01.com";
    let api_token = std::env::var("MEALIE_TOKEN").unwrap();

    let client = reqwest::Client::new();

    let slug: String = client
        .post(format!("{}/api/recipes", base_url))
        .bearer_auth(&api_token)
        .json(&json!({
            "name": &recipe.name
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    println!("Created recipe with slug: {slug}");

    let mut recipe_value: serde_json::Value = client
        .get(format!("{}/api/recipes/{}", base_url, slug))
        .bearer_auth(&api_token)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();

    println!("Base state: {:?}", recipe_value);

    recipe_value["description"] = json!(&recipe.description);
    recipe_value["recipeIngredient"] = json!(
        &recipe
            .ingredients
            .iter()
            .map(|note| {
                json!({
                    "note": note,
                })
            })
            .collect::<Vec<_>>()
    );

    recipe_value["recipeInstructions"] = json!(
        &recipe
            .steps
            .iter()
            .map(|s| {
                json!({
                    "id": null,
                    "title": "",
                    "text": s.text,
                    "ingredientReferences": [],
                })
            })
            .collect::<Vec<_>>()
    );

    let _ = client
        .put(format!("{}/api/recipes/{}", base_url, slug))
        .bearer_auth(&api_token)
        .json(&recipe_value)
        .send()
        .await
        .unwrap();

    let referenced_frames: std::collections::HashSet<u32> =
        recipe.steps.iter().filter_map(|s| s.image_frame).collect();

    let mut frame_to_asset: HashMap<u32, String> = HashMap::new();

    for frame_num in referenced_frames {
        println!("Frame number: {}", frame_num);
        let path = format!("frames/{vid_id}/frame_{frame_num}.png"); // adjust to your actual frame storage
        let file_bytes = tokio::fs::read(&path).await.unwrap();

        let part = reqwest::multipart::Part::bytes(file_bytes)
            .file_name(format!("{frame_num}.png"))
            .mime_str("image/png")
            .unwrap();

        let form = reqwest::multipart::Form::new()
            .part("file", part)
            .text("name", format!("frame-{frame_num}"))
            .text("icon", "mdi-file-image")
            .text("extension", "png");

        let asset: AssetUploadResponse = client
            .post(format!("{base_url}/api/recipes/{slug}/assets"))
            .bearer_auth(&api_token)
            .multipart(form)
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();

        frame_to_asset.insert(frame_num, asset.file_name);
    }

    println!("test: {:?}", frame_to_asset);

    let steps = recipe_value["recipeInstructions"]
        .as_array()
        .expect("recipeInstructions should be an array");

    let mut patched_instructions = Vec::new();

    let recipe_id = recipe_value["id"]
        .as_str()
        .expect("recipe should have an id field")
        .to_string();

    for (i, step_value) in steps.iter().enumerate() {
        let mut step_obj = step_value.clone(); // preserve id + any other fields Mealie wants back

        if let Some(extracted_step) = recipe.steps.get(i) {
            if let Some(frame_num) = extracted_step.image_frame {
                if let Some(file_name) = frame_to_asset.get(&frame_num) {
                    let original_text = step_value["text"].as_str().unwrap_or("");
                    let new_text = format!(
                        "{original_text}<img src=\"/api/media/recipes/{recipe_id}/assets/{file_name}\" height=\"100%\" width=\"100%\"/>"
                    );
                    step_obj["text"] = json!(new_text);
                }
            }
        }

        patched_instructions.push(step_obj);
    }

    let patch_body = json!({ "recipeInstructions": patched_instructions });

    client
        .patch(format!("{base_url}/api/recipes/{slug}"))
        .bearer_auth(&api_token)
        .json(&patch_body)
        .send()
        .await
        .unwrap();

    println!(
        "Patched {} steps with embedded images",
        frame_to_asset.len()
    );

    let image_bytes = fs::read(format!("frames/{vid_id}/frame_{}.png", recipe.thumbnail)).unwrap();

    let part = reqwest::multipart::Part::bytes(image_bytes)
        .file_name("thumbnail.png")
        .mime_str("image/png")
        .unwrap();

    let form = reqwest::multipart::Form::new()
        .part("image", part)
        .text("extension", "png");

    client
        .put(format!("{base_url}/api/recipes/{slug}/image"))
        .bearer_auth(&api_token)
        .multipart(form)
        .send()
        .await
        .unwrap();

    println!("Recipe thumbnail uploaded");
}
