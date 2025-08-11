//! Utility functions

use anyhow::Result;
use tokio::fs;
use tracing::{info, warn};

/// Download audio from URL to temporary file
pub async fn download_audio(url: &str) -> Result<String> {
    info!("Downloading audio from: {}", url);
    
    let response = reqwest::get(url).await
        .map_err(|e| anyhow::anyhow!("Failed to download from URL: {}", e))?;
    
    if !response.status().is_success() {
        return Err(anyhow::anyhow!("Failed to download audio: HTTP {}", response.status()));
    }

    // Content-Type 확인
    let content_type = response.headers()
        .get("content-type")
        .and_then(|ct| ct.to_str().ok())
        .unwrap_or("unknown");
    info!("Downloaded content type: {}", content_type);

    // 임시 파일에 오디오 저장
    let temp_file = tempfile::NamedTempFile::new()
        .map_err(|e| anyhow::anyhow!("Failed to create temp file: {}", e))?;
    let temp_path = temp_file.path().to_str().unwrap().to_string();
    
    let bytes = response.bytes().await
        .map_err(|e| anyhow::anyhow!("Failed to read response bytes: {}", e))?;
    
    fs::write(&temp_path, &bytes).await
        .map_err(|e| anyhow::anyhow!("Failed to write temp file: {}", e))?;
    
    info!("Downloaded {} bytes to: {}", bytes.len(), temp_path);
    
    // 임시 파일 자동 정리 방지
    std::mem::forget(temp_file);
    Ok(temp_path)
}

/// Clean up temporary file with error handling
pub async fn cleanup_temp_file(path: &str) {
    if let Err(e) = fs::remove_file(path).await {
        warn!("Failed to remove temporary file '{}': {}", path, e);
    } else {
        info!("Temporary file cleaned up successfully: {}", path);
    }
}