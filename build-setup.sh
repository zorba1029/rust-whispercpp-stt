#!/bin/bash

# M1 Mac용 STT 웹서버 설정 스크립트 (Rust 2024 Edition)

echo "🍎 M1 Mac용 STT 웹서버 설정을 시작합니다... (Rust 2024 Edition)"

# Rust 버전 확인
echo "🦀 Rust 버전 확인 중..."
if ! command -v rustc &> /dev/null; then
    echo "⚠️  Rust가 설치되지 않았습니다. https://rustup.rs/ 에서 설치해주세요."
    exit 1
fi

RUST_VERSION=$(rustc --version | grep -oE '[0-9]+\.[0-9]+' | head -1)
REQUIRED_VERSION="1.85"

if [ "$(printf '%s\n' "$REQUIRED_VERSION" "$RUST_VERSION" | sort -V | head -n1)" != "$REQUIRED_VERSION" ]; then
    echo "⚠️  Rust $REQUIRED_VERSION 이상이 필요합니다. 현재 버전: $RUST_VERSION"
    echo "Rust 업데이트를 진행합니다..."
    rustup update
else
    echo "✅ Rust 버전 확인됨: $RUST_VERSION"
fi

# Xcode Command Line Tools 확인
echo "📋 Xcode Command Line Tools 확인 중..."
if ! command -v gcc &> /dev/null; then
    echo "⚠️  Xcode Command Line Tools가 필요합니다. 설치를 진행합니다..."
    xcode-select --install
    echo "설치 완료 후 이 스크립트를 다시 실행해주세요."
    exit 1
else
    echo "✅ Xcode Command Line Tools 확인됨"
fi

# Homebrew 확인 및 설치
echo "🍺 Homebrew 확인 중..."
if ! command -v brew &> /dev/null; then
    echo "⚠️  Homebrew가 설치되지 않았습니다. 설치를 진행합니다..."
    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    
    # M1 Mac의 경우 PATH 설정
    if [[ $(uname -m) == "arm64" ]]; then
        echo 'eval "$(/opt/homebrew/bin/brew shellenv)"' >> ~/.zshrc
        eval "$(/opt/homebrew/bin/brew shellenv)"
    fi
else
    echo "✅ Homebrew 확인됨"
fi

# FFmpeg 설치 (오디오 변환용)
echo "🎵 FFmpeg 설치 중..."
if ! command -v ffmpeg &> /dev/null; then
    brew install ffmpeg
else
    echo "✅ FFmpeg 이미 설치됨"
fi

# pkg-config 설치 (whisper-rs 컴파일용)
echo "🔧 pkg-config 설치 중..."
if ! command -v pkg-config &> /dev/null; then
    brew install pkg-config
else
    echo "✅ pkg-config 이미 설치됨"
fi

# 모델 디렉토리 생성
echo "📁 모델 디렉토리 생성 중..."
mkdir -p models

# Whisper 모델 다운로드
echo "🤖 Whisper 모델 다운로드 중..."

# Base 모델 (권장 - 속도와 정확도의 균형)
if [ ! -f "models/ggml-base.bin" ]; then
    echo "Base 모델 다운로드 중..."
    curl -L "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin" -o "models/ggml-base.bin"
else
    echo "✅ Base 모델 이미 존재함"
fi

# Small 모델 (더 나은 정확도)
if [ ! -f "models/ggml-small.bin" ]; then
    echo "Small 모델 다운로드 중..."
    curl -L "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin" -o "models/ggml-small.bin"
else
    echo "✅ Small 모델 이미 존재함"
fi

# Tiny 모델 (빠른 처리용)
if [ ! -f "models/ggml-tiny.bin" ]; then
    echo "Tiny 모델 다운로드 중..."
    curl -L "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin" -o "models/ggml-tiny.bin"
else
    echo "✅ Tiny 모델 이미 존재함"
fi

# 한국어 특화 모델 다운로드 (선택사항)
read -p "한국어 특화를 위해 Medium 모델도 다운로드하시겠습니까? (y/N): " download_medium
if [[ $download_medium =~ ^[Yy]$ ]]; then
    if [ ! -f "models/ggml-medium.bin" ]; then
        echo "Medium 모델 다운로드 중... (시간이 다소 걸릴 수 있습니다)"
        curl -L "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-medium.bin" -o "models/ggml-medium.bin"
    else
        echo "✅ Medium 모델 이미 존재함"
    fi
fi

# Rust 2024 최적화를 위한 .cargo/config.toml 설정
echo "⚙️  Rust 2024 컴파일 최적화 설정 중..."
mkdir -p .cargo
cat > .cargo/config.toml << EOF
# Rust 2024 Edition 최적화 설정

[build]
target = "aarch64-apple-darwin"

# Rust 2024에서 기본값이 된 resolver 설정
[resolver]
incompatible-rust-version = "fallback"

# M1 Mac 최적화 컴파일 플래그
[target.aarch64-apple-darwin]
rustflags = [
    "-C", "target-cpu=native",
    "-C", "opt-level=3",
    "-C", "lto=fat",
]

# 환경 변수 설정
[env]
MACOSX_DEPLOYMENT_TARGET = "11.0"
RUST_LOG = "info"

# cargo 명령어 단축키
[alias]
r = "run"
rr = "run --release"
b = "build"
br = "build --release"
t = "test"
c = "check"
f = "fmt"
l = "clippy"
EOF

# rustfmt.toml 설정
echo "🎨 코드 포맷팅 설정 중..."
cat > rustfmt.toml << EOF
# Rust 2024 Edition 포맷팅 설정
edition = "2024"

# 기본 설정
max_width = 100
hard_tabs = false
tab_spaces = 4

# 2024 Edition 스타일
use_small_heuristics = "Default"
imports_granularity = "Crate"
group_imports = "StdExternalCrate"
wrap_comments = true
format_code_in_doc_comments = true

# 함수 및 구조체 포맷팅
fn_args_layout = "Tall"
brace_style = "SameLineWhere"
control_brace_style = "AlwaysSameLine"

# 기타 설정
trailing_comma = "Vertical"
match_arm_trailing_comma = true
use_field_init_shorthand = true
force_explicit_abi = true
condense_wildcard_suffixes = true
color = "Auto"
unstable_features = false
EOF

# 샘플 오디오 파일 생성
echo "🎤 샘플 오디오 디렉토리 생성..."
mkdir -p samples

# 환경 변수 설정
echo "🌍 환경 변수 설정..."
cat >> ~/.zshrc << EOF

# STT WebServer 환경 변수 (Rust 2024)
export WHISPER_MODEL_PATH="$(pwd)/models"
export STT_SERVER_PORT="3000"
export RUST_LOG="info"
export WHISPER_MODEL="base"
EOF

# Cargo 의존성 체크 및 프리컴파일
echo "📦 의존성 확인 및 프리컴파일..."
cargo check
if [ $? -eq 0 ]; then
    echo "✅ 의존성 확인 완료"
else
    echo "⚠️  의존성 문제가 있습니다. 수동으로 확인해주세요."
fi

echo ""
echo "🎉 M1 Mac용 STT 웹서버 설정이 완료되었습니다! (Rust 2024 Edition)"
echo ""
echo "다음 명령어로 서버를 실행할 수 있습니다:"
echo "  cargo run --release"
echo ""
echo "🚀 Rust 2024 Edition 새로운 기능:"
echo "  - Rust-version aware dependency resolver"
echo "  - 향상된 lint 시스템"
echo "  - 개선된 컴파일 최적화"
echo "  - 더 엄격한 타입 안전성"
echo ""
echo "📊 성능 팁:"
echo "  - Base 모델: 일반적인 용도에 권장"
echo "  - Small 모델: 더 나은 정확도가 필요한 경우"
echo "  - Tiny 모델: 빠른 처리가 필요한 경우"
echo "  - Medium 모델: 한국어나 복잡한 오디오에 권장"
echo ""
echo "🔗 API 테스트:"
echo "  curl -X POST 'http://localhost:3000/transcribe?audio_url=YOUR_AUDIO_URL&model=base&language=ko'"
echo ""
echo "터미널을 다시 시작하거나 'source ~/.zshrc'를 실행하여 환경 변수를 적용하세요."