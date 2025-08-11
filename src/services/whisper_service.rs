//! Whisper service implementation

use anyhow::Result;
use std::process::Stdio;
use tokio::fs;
use tracing::{info, warn, error};
use crate::models::{SttResponse, Segment};

/// Whisper service using whisper.cpp executable
pub struct WhisperService {
    pub model_path: String,
    pub whisper_cpp_path: String,
}

impl WhisperService {
    /// Creates a new `WhisperService`.
    pub async fn new(model_path: &str, whisper_cpp_path: Option<&str>) -> Result<Self> {
        info!("Initializing Whisper service with model: {}", model_path);
        
        // 모델 파일 존재 확인
        if !tokio::fs::metadata(model_path).await.is_ok() {
            return Err(anyhow::anyhow!("Model file not found: {}", model_path));
        }
        
        // whisper.cpp 실행파일 경로 설정 (Homebrew 설치 고려)
        let whisper_cpp_path = whisper_cpp_path
            .unwrap_or("whisper-cli")
            .to_string();
            
        // whisper.cpp 실행파일 존재 확인
        if let Err(_) = tokio::process::Command::new(&whisper_cpp_path)
            .arg("--help")
            .output()
            .await
        {
            // 시스템에 whisper가 없다면 에러 메시지와 함께 설치 방법 안내
            return Err(anyhow::anyhow!(
                "whisper.cpp executable not found at '{}'. Please install whisper.cpp:\n\
                 1. Clone whisper.cpp: git clone https://github.com/ggerganov/whisper.cpp.git\n\
                 2. Build: cd whisper.cpp && make\n\
                 3. Copy executable or add to PATH", 
                whisper_cpp_path
            ));
        }
        
        info!("✅ Whisper service initialized successfully");
        info!("Using whisper.cpp executable: {}", whisper_cpp_path);
        
        Ok(Self { 
            model_path: model_path.to_string(),
            whisper_cpp_path,
        })
    }

    /// Transcribes the given audio file into text.
    pub async fn transcribe(&self, audio_path: &str, language: Option<&str>) -> Result<SttResponse> {
        info!("Transcribing audio file with whisper.cpp: {}", audio_path);

        // 음성 파일을 WAV로 변환 (whisper.cpp 요구사항)
        let wav_path = self.ensure_wav_format(audio_path).await?;
        
        // whisper.cpp 실행을 위한 명령 구성
        let mut cmd = tokio::process::Command::new(&self.whisper_cpp_path);
        
        cmd.arg("-m").arg(&self.model_path);  // 모델 파일
        cmd.arg("-f").arg(&wav_path);         // 음성 파일
        cmd.arg("--output-json");             // JSON 출력 형식
        cmd.arg("--no-prints");               // 불필요한 출력 억제
        
        // 언어 설정
        if let Some(lang) = language {
            cmd.arg("-l").arg(lang);
            info!("Set language to: {}", lang);
        } else {
            info!("Using automatic language detection");
        }
        
        // 임시 출력 파일 설정
        let output_dir = tempfile::tempdir()?;
        let output_prefix = output_dir.path().join("whisper_output");
        cmd.arg("-of").arg(&output_prefix);

        info!("Running whisper.cpp command...");
        
        // 명령 실행
        let output = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            error!("whisper.cpp failed - stdout: {}, stderr: {}", stdout, stderr);
            return Err(anyhow::anyhow!("whisper.cpp execution failed: {}", stderr));
        }

        info!("whisper.cpp completed successfully");

        // JSON 출력 파일 읽기
        let json_file = format!("{}.json", output_prefix.to_string_lossy());
        let json_content = match fs::read_to_string(&json_file).await {
            Ok(content) => content,
            Err(e) => {
                warn!("Could not read JSON output, falling back to text output: {}", e);
                // JSON 파일이 없으면 텍스트 출력으로 폴백
                self.parse_text_output(&output).await?
            }
        };

        // JSON 파싱 시도
        let response = if json_content.starts_with('{') {
            self.parse_whisper_json(&json_content).await?
        } else {
            // 단순 텍스트 응답
            SttResponse {
                text: json_content.trim().to_string(),
                language: language.map(|s| s.to_string()),
                segments: None,
            }
        };

        // 임시 파일 정리
        if wav_path != audio_path {
            let _ = fs::remove_file(&wav_path).await;
        }
        let _ = fs::remove_file(&json_file).await;

        info!("Transcription completed. Text: '{}'", response.text);
        Ok(response)
    }

    async fn ensure_wav_format(&self, audio_path: &str) -> Result<String> {
        let path_lower = audio_path.to_lowercase();
        
        if path_lower.ends_with(".wav") {
            return Ok(audio_path.to_string());
        }

        info!("Converting audio to WAV format for whisper.cpp");
        
        // 임시 WAV 파일 생성
        let temp_file = tempfile::NamedTempFile::with_suffix(".wav")?;
        let temp_path = temp_file.path().to_str().unwrap().to_string();
        
        // ffmpeg를 사용해 WAV로 변환
        let output = tokio::process::Command::new("ffmpeg")
            .args([
                "-i", audio_path,
                "-ar", "16000",           // 16kHz 샘플링 레이트
                "-ac", "1",               // 모노 채널
                "-c:a", "pcm_s16le",      // PCM 16-bit little endian
                "-f", "wav",              // WAV 포맷
                "-y",                     // 덮어쓰기
                &temp_path
            ])
            .output()
            .await?;
        
        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow::anyhow!("FFmpeg conversion failed: {}", error_msg));
        }
        
        info!("Audio converted to WAV: {}", temp_path);
        
        // 임시 파일 경로를 반환 (호출자가 정리해야 함)
        std::mem::forget(temp_file); // 자동 정리 방지
        Ok(temp_path)
    }

    async fn parse_text_output(&self, output: &std::process::Output) -> Result<String> {
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        
        // whisper.cpp는 종종 stderr에 텍스트를 출력함
        let combined = format!("{}\n{}", stdout, stderr);
        
        // 실제 전사 텍스트 추출 (whisper.cpp 출력 형식에 맞게 조정 필요)
        for line in combined.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() 
                && !trimmed.starts_with("whisper_")
                && !trimmed.starts_with("[")
                && !trimmed.contains("processing")
                && !trimmed.contains("ms")
            {
                if trimmed.len() > 10 { // 의미있는 텍스트인지 확인
                    return Ok(trimmed.to_string());
                }
            }
        }
        
        // 기본값 반환
        Ok("Transcription completed (no text extracted)".to_string())
    }

    async fn parse_whisper_json(&self, json_content: &str) -> Result<SttResponse> {
        // whisper.cpp JSON 출력 파싱
        let json_value: serde_json::Value = serde_json::from_str(json_content)
            .map_err(|e| anyhow::anyhow!("Failed to parse JSON: {}", e))?;
        
        info!("Parsing whisper JSON output...");
        
        // whisper-cli 형식: transcription 배열에서 텍스트 추출
        let mut full_text = String::new();
        let mut segments = Vec::new();
        
        if let Some(transcription_array) = json_value.get("transcription").and_then(|t| t.as_array()) {
            info!("Found {} transcription segments", transcription_array.len());
            
            for (i, segment) in transcription_array.iter().enumerate() {
                if let Some(text) = segment.get("text").and_then(|t| t.as_str()) {
                    let trimmed_text = text.trim();
                    if !trimmed_text.is_empty() {
                        full_text.push_str(trimmed_text);
                        
                        // 오프셋에서 시간 정보 추출
                        let start_time = segment.get("offsets")
                            .and_then(|o| o.get("from"))
                            .and_then(|f| f.as_u64())
                            .unwrap_or(0) as f32 / 1000.0; // ms -> s
                            
                        let end_time = segment.get("offsets")
                            .and_then(|o| o.get("to"))
                            .and_then(|t| t.as_u64())
                            .unwrap_or(0) as f32 / 1000.0; // ms -> s
                        
                        segments.push(Segment {
                            start: start_time,
                            end: end_time,
                            text: trimmed_text.to_string(),
                        });
                        
                        info!("Segment {}: [{:.2}s - {:.2}s] '{}'", i, start_time, end_time, trimmed_text);
                    }
                }
            }
        }
        
        // 대체 방법: 단일 text 필드 체크
        if full_text.is_empty() {
            if let Some(text) = json_value.get("text").and_then(|t| t.as_str()) {
                full_text = text.trim().to_string();
            }
        }
        
        // 언어 감지 정보 (result.language에서 추출)
        let language = json_value
            .get("result")
            .and_then(|r| r.get("language"))
            .and_then(|l| l.as_str())
            .or_else(|| json_value.get("language").and_then(|l| l.as_str()))
            .map(|s| s.to_string());
        
        info!("Parsed transcription: '{}'", full_text);
        info!("Detected language: {:?}", language);
            
        Ok(SttResponse {
            text: full_text,
            language,
            segments: if segments.is_empty() { None } else { Some(segments) },
        })
    }
}