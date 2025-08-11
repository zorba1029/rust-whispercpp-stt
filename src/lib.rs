//! STT WebServer Library
//! 
//! A Speech-to-Text web server implementation using whisper.cpp with M1 Mac optimizations.

pub mod models;
pub mod services;
pub mod handlers;
pub mod utils;
pub mod config;

// Re-export commonly used types
pub use models::{AppState, SttRequest, SttResponse, ErrorResponse, Segment};
pub use services::WhisperService;
pub use handlers::{transcribe_audio, transcribe_file, transcribe_local_file, health_check, model_status};
pub use utils::{download_audio, cleanup_temp_file};
pub use config::Config;