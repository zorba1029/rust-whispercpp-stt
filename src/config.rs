//! Configuration management

use std::env;

#[derive(Clone)]
pub struct Config {
    pub model_name: String,
    pub model_path: String,
    pub whisper_cpp_path: Option<String>,
    pub server_port: String,
    pub server_addr: String,
}

impl Config {
    pub fn from_env() -> Self {
        let model_name = env::var("WHISPER_MODEL")
            // .unwrap_or_else(|_| "base".to_string());
            .unwrap_or_else(|_| "medium".to_string());
        
        let model_path = format!("models/ggml-{}.bin", model_name);
        
        let whisper_cpp_path = env::var("WHISPER_CPP_PATH").ok();
        
        let server_port = env::var("STT_SERVER_PORT")
            .unwrap_or_else(|_| "3000".to_string());
        
        let server_addr = format!("0.0.0.0:{}", server_port);

        Self {
            model_name,
            model_path,
            whisper_cpp_path,
            server_port,
            server_addr,
        }
    }

    pub fn display_info(&self) {
        tracing::info!("🤖 Using model: {}", self.model_name);
        tracing::info!("📁 Model path: {}", self.model_path);
        tracing::info!("🔧 Whisper executable: {}", 
            self.whisper_cpp_path.as_deref().unwrap_or("whisper (from PATH)"));
        tracing::info!("🚀 Server starting on: http://{}", self.server_addr);
    }
}