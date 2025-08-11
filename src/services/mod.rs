//! Services module
//! 
//! Pure Rust implementation using whisper.cpp executable (no Python/GIL issues)

pub mod whisper_service;

pub use whisper_service::WhisperService;