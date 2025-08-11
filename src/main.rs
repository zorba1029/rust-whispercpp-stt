//! STT WebServer - Speech-to-Text web server using whisper.cpp
//! 
//! A high-performance STT web server optimized for M1 Mac with real Whisper functionality.

use axum::{routing::post, Router};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;
use anyhow::Result;

use stt_webserver::*;

#[tokio::main]
async fn main() -> Result<()> {
    // 로깅 설정
    tracing_subscriber::fmt::init();

    info!("🍎 Starting STT WebServer on M1 Mac with whisper.cpp...");

    // 설정 로드
    let config = Config::from_env();
    config.display_info();

    // Whisper 서비스 초기화
    let whisper_service = WhisperService::new(&config.model_path, config.whisper_cpp_path.as_deref())
        .await
        .expect("Failed to initialize Whisper service");

    info!("✅ Whisper service initialized successfully");

    // 앱 상태 생성
    let app_state = AppState::new(whisper_service);

    // 라우터 설정
    let app = create_router()
        .with_state(app_state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    display_startup_info();

    // 서버 시작
    let listener = tokio::net::TcpListener::bind(&config.server_addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

/// Create application router with all endpoints
fn create_router() -> Router<AppState> {
    Router::new()
        .route("/transcribe", post(transcribe_audio))           // URL 기반 전사
        .route("/transcribe/upload", post(transcribe_file))     // 파일 업로드 전사
        .route("/transcribe/local", post(transcribe_local_file)) // 로컬 파일 경로 전사 (개발용)
        .route("/health", axum::routing::get(health_check))
        .route("/model", axum::routing::get(model_status))
}

/// Display startup information
fn display_startup_info() {
    info!("⚡ Real Whisper functionality via whisper.cpp executable!");
    info!("📖 Available endpoints:");
    info!("   POST /transcribe        - Transcribe audio from URL");
    info!("   POST /transcribe/upload - Upload and transcribe local files");
    info!("   POST /transcribe/local  - Transcribe local file by path (dev only)");
    info!("   GET  /health            - Health check");
    info!("   GET  /model             - Model status");
    info!("");
    info!("🎯 Example usage:");
    info!("   # URL 기반:");
    info!("   curl -X POST 'http://localhost:3000/transcribe?audio_url=https://example.com/audio.mp3&language=ko'");
    info!("");
    info!("   # 파일 업로드:");
    info!("   curl -X POST http://localhost:3000/transcribe/upload -F 'file=@audio.mp3' -F 'language=ko'");
    info!("");
    info!("   # 로컬 파일 경로 (개발용):");
    info!("   curl -X POST 'http://localhost:3000/transcribe/local?file_path=/path/to/audio.mp3&language=ko'");
}

//> WHISPER_CPP_PATH="whisper-cli" cargo run