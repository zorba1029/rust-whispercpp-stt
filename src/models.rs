//! Data models for STT API

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::services::WhisperService;

#[derive(Deserialize)]
pub struct SttRequest {
    pub audio_url: String,
    pub model: Option<String>, // whisper model (tiny, base, small, medium, large)
    pub language: Option<String>, // 언어 코드 (auto-detect if None)
}

#[derive(Serialize)]
pub struct SttResponse {
    pub text: String,
    pub language: Option<String>,
    pub segments: Option<Vec<Segment>>,
}

#[derive(Serialize)]
pub struct Segment {
    pub start: f32,
    pub end: f32,
    pub text: String,
}

#[derive(Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Application state shared across handlers
#[derive(Clone)]
pub struct AppState {
    pub whisper_service: Arc<WhisperService>,
}

impl AppState {
    pub fn new(whisper_service: WhisperService) -> Self {
        Self {
            whisper_service: Arc::new(whisper_service),
        }
    }
}