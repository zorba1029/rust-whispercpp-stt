//! HTTP request handlers

use axum::{
    extract::{Query, Multipart},
    http::StatusCode,
    response::Json,
};
use std::collections::HashMap;
use tracing::{info, error};
use crate::models::{AppState, SttRequest, SttResponse, ErrorResponse};
use crate::utils::{download_audio, cleanup_temp_file};

/// STT API 핸들러 (URL 기반)
pub async fn transcribe_audio(
    axum::extract::State(state): axum::extract::State<AppState>,
    Query(params): Query<SttRequest>,
) -> Result<Json<SttResponse>, (StatusCode, Json<ErrorResponse>)> {
    info!("=== New Transcription Request (whisper.cpp) ===");
    info!("Audio URL: {}", params.audio_url);
    info!("Language: {:?}", params.language);
    info!("Model: {:?}", params.model);

    // 오디오 다운로드
    let audio_path = match download_audio(&params.audio_url).await {
        Ok(path) => {
            info!("Audio downloaded successfully to: {}", path);
            path
        },
        Err(e) => {
            error!("Failed to download audio: {}", e);
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: format!("Failed to download audio: {}", e),
                }),
            ));
        }
    };

    // 음성 전사 (whisper.cpp 실행파일 사용)
    let result = match state.whisper_service
        .transcribe(&audio_path, params.language.as_deref())
        .await
    {
        Ok(response) => {
            info!("Transcription successful!");
            response
        },
        Err(e) => {
            error!("Transcription failed: {}", e);
            // 임시 파일 정리
            cleanup_temp_file(&audio_path).await;
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Transcription failed: {}", e),
                }),
            ));
        }
    };

    // 임시 파일 정리
    cleanup_temp_file(&audio_path).await;

    info!("=== Transcription Request Complete ===");
    Ok(Json(result))
}

/// 로컬 파일 업로드를 위한 STT API 핸들러
pub async fn transcribe_file(
    axum::extract::State(state): axum::extract::State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<SttResponse>, (StatusCode, Json<ErrorResponse>)> {
    info!("=== New File Upload Transcription Request ===");

    let mut audio_path: Option<String> = None;
    let mut language: Option<String> = None;

    // 멀티파트 데이터 처리
    while let Some(field) = multipart.next_field().await.unwrap_or(None) {
        let field_name = field.name().unwrap_or("").to_string();
        
        match field_name.as_str() {
            "file" => {
                // 오디오 파일 저장
                let filename = field.file_name()
                    .map(|f| f.to_string())
                    .unwrap_or_else(|| "uploaded_audio".to_string());
                
                info!("Receiving file: {}", filename);
                
                let data = match field.bytes().await {
                    Ok(bytes) => bytes,
                    Err(e) => {
                        error!("Failed to read file data: {}", e);
                        return Err((
                            StatusCode::BAD_REQUEST,
                            Json(ErrorResponse {
                                error: format!("Failed to read file: {}", e),
                            }),
                        ));
                    }
                };

                // 임시 파일에 저장
                let temp_file = match tempfile::NamedTempFile::new() {
                    Ok(file) => file,
                    Err(e) => {
                        error!("Failed to create temp file: {}", e);
                        return Err((
                            StatusCode::INTERNAL_SERVER_ERROR,
                            Json(ErrorResponse {
                                error: format!("Failed to create temp file: {}", e),
                            }),
                        ));
                    }
                };
                
                let temp_path = temp_file.path().to_str().unwrap().to_string();
                
                if let Err(e) = tokio::fs::write(&temp_path, &data).await {
                    error!("Failed to write temp file: {}", e);
                    return Err((
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(ErrorResponse {
                            error: format!("Failed to write temp file: {}", e),
                        }),
                    ));
                }

                info!("File saved to: {} ({} bytes)", temp_path, data.len());
                
                // 자동 정리 방지
                std::mem::forget(temp_file);
                audio_path = Some(temp_path);
            },
            "language" => {
                // 언어 매개변수
                if let Ok(lang_bytes) = field.bytes().await {
                    language = Some(String::from_utf8_lossy(&lang_bytes).into_owned());
                    info!("Language parameter: {:?}", language);
                }
            },
            _ => {
                // 다른 필드는 무시
                info!("Ignoring field: {}", field_name);
            }
        }
    }

    let audio_path = match audio_path {
        Some(path) => path,
        None => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: "No audio file provided".to_string(),
                }),
            ));
        }
    };

    // 음성 전사 실행
    let result = match state.whisper_service
        .transcribe(&audio_path, language.as_deref())
        .await
    {
        Ok(response) => {
            info!("File transcription successful!");
            response
        },
        Err(e) => {
            error!("File transcription failed: {}", e);
            cleanup_temp_file(&audio_path).await;
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Transcription failed: {}", e),
                }),
            ));
        }
    };

    // 임시 파일 정리
    cleanup_temp_file(&audio_path).await;

    info!("=== File Transcription Request Complete ===");
    Ok(Json(result))
}

/// 로컬 파일 경로를 사용한 STT API 핸들러 (개발/테스트용)
pub async fn transcribe_local_file(
    axum::extract::State(state): axum::extract::State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<SttResponse>, (StatusCode, Json<ErrorResponse>)> {
    info!("=== New Local File Transcription Request ===");

    let file_path = match params.get("file_path") {
        Some(path) => path,
        None => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: "file_path parameter is required".to_string(),
                }),
            ));
        }
    };

    let language = params.get("language").map(|s| s.as_str());

    info!("Local file path: {}", file_path);
    info!("Language: {:?}", language);

    // 파일 존재 확인
    if !tokio::fs::metadata(file_path).await.is_ok() {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: format!("File not found: {}", file_path),
            }),
        ));
    }

    // 음성 전사 실행
    let result = match state.whisper_service
        .transcribe(file_path, language)
        .await
    {
        Ok(response) => {
            info!("Local file transcription successful!");
            response
        },
        Err(e) => {
            error!("Local file transcription failed: {}", e);
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: format!("Transcription failed: {}", e),
                }),
            ));
        }
    };

    info!("=== Local File Transcription Request Complete ===");
    Ok(Json(result))
}

/// 헬스 체크 엔드포인트
pub async fn health_check() -> Json<HashMap<String, String>> {
    let mut response = HashMap::new();
    response.insert("status".to_string(), "healthy".to_string());
    response.insert("service".to_string(), "STT WebServer with whisper.cpp".to_string());
    Json(response)
}

/// 모델 상태 확인 엔드포인트
pub async fn model_status(
    axum::extract::State(state): axum::extract::State<AppState>,
) -> Json<HashMap<String, String>> {
    let mut response = HashMap::new();
    response.insert("status".to_string(), "loaded".to_string());
    response.insert("model_path".to_string(), state.whisper_service.model_path.clone());
    response.insert("whisper_executable".to_string(), state.whisper_service.whisper_cpp_path.clone());
    response.insert("backend".to_string(), "whisper.cpp executable".to_string());
    Json(response)
}