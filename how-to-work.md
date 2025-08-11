# rust-candle-stt 프로젝트 동작 방식 설명

## 개요

이 프로젝트는 whisper.cpp를 활용하여 음성 파일을 텍스트로 변환하는 STT(Speech-to-Text) 웹 서버를 Rust로 구현한 것입니다. M1 Mac에 최적화되어 있으며, whisper.cpp는 HomeBrew를 통해 설치하여 사용하고 있습니다.

## 아키텍처 구성

### 1. 기술 스택

- **언어**: Rust 2024 Edition (1.85+)
- **웹 프레임워크**: Axum + Tokio (비동기 런타임)
- **STT 엔진**: whisper.cpp (HomeBrew로 설치)
- **오디오 처리**: FFmpeg (오디오 포맷 변환)
- **모델**: OpenAI Whisper의 GGML 포맷 모델

### 2. 주요 구성 요소

```
rust-candle-stt/
├── src/
│   ├── main.rs              # 서버 진입점
│   ├── lib.rs               # 라이브러리 모듈 정의
│   ├── config.rs            # 환경 설정 관리
│   ├── models.rs            # 데이터 모델 정의
│   ├── handlers.rs          # HTTP 요청 핸들러
│   ├── utils.rs             # 유틸리티 함수
│   └── services/
│       ├── mod.rs           # 서비스 모듈
│       ├── whisper_service.rs        # whisper.cpp 서비스
│       └── python_whisper_service.rs # Python whisper 대체 서비스
├── models/                  # Whisper 모델 파일 (.bin)
├── audios/                  # 테스트용 오디오 파일
├── Cargo.toml              # Rust 프로젝트 설정
└── build-setup.sh          # 환경 설정 스크립트
```

## 동작 방식

### 1. 서버 초기화 과정

1. **환경 변수 로드** (`config.rs`)
   - `WHISPER_MODEL`: 사용할 모델 (기본값: "base")
   - `STT_SERVER_PORT`: 서버 포트 (기본값: 3000)
   - `WHISPER_CPP_PATH`: whisper 실행파일 경로 (기본값: "whisper-cli")

2. **Whisper 서비스 초기화** (`whisper_service.rs`)
   - 모델 파일 존재 확인 (`models/ggml-{model}.bin`)
   - whisper.cpp 실행파일 확인 (HomeBrew로 설치된 `whisper-cli`)

3. **HTTP 서버 시작** (`main.rs`)
   - Axum 라우터 설정
   - CORS 및 트레이싱 미들웨어 추가

### 2. STT 처리 흐름

#### 엔드포인트별 처리 과정

**1) URL 기반 전사 (`/transcribe`)**
```
클라이언트 요청 → 오디오 다운로드 → WAV 변환 → whisper.cpp 실행 → JSON 파싱 → 응답
```

**2) 파일 업로드 전사 (`/transcribe/upload`)**
```
파일 업로드 → 임시 저장 → WAV 변환 → whisper.cpp 실행 → JSON 파싱 → 응답
```

**3) 로컬 파일 전사 (`/transcribe/local`)**
```
파일 경로 확인 → WAV 변환 → whisper.cpp 실행 → JSON 파싱 → 응답
```

### 3. 핵심 처리 로직

#### WhisperService (`whisper_service.rs`)

1. **오디오 포맷 변환**
   ```rust
   // WAV 포맷이 아닌 경우 FFmpeg로 변환
   ffmpeg -i input.mp3 -ar 16000 -ac 1 -c:a pcm_s16le -f wav output.wav
   ```
   - 16kHz 샘플링 레이트
   - 모노 채널
   - PCM 16-bit little endian 포맷

2. **whisper.cpp 실행**
   ```bash
   whisper-cli -m models/ggml-base.bin -f audio.wav --output-json --no-prints -l ko -of output_prefix
   ```
   - `-m`: 모델 파일 경로
   - `-f`: 입력 오디오 파일
   - `--output-json`: JSON 형식 출력
   - `-l`: 언어 지정 (선택사항)
   - `-of`: 출력 파일 프리픽스

3. **결과 파싱**
   - whisper.cpp가 생성한 JSON 파일 읽기
   - 전사 텍스트, 세그먼트, 언어 정보 추출
   - 구조화된 응답 생성

## whisper.cpp 설치 및 설정

### HomeBrew를 통한 설치

현재 프로젝트는 whisper.cpp를 소스에서 빌드하는 대신 HomeBrew를 통해 설치한 버전을 사용합니다:

```bash
# whisper.cpp 설치 (아마도 whisper-cpp 패키지)
brew install whisper-cpp

# 또는 whisper 관련 패키지 검색
brew search whisper
```

설치 후 `whisper-cli` 또는 관련 실행파일이 시스템 PATH에 추가됩니다.

### 모델 파일

Whisper 모델은 GGML 포맷으로 변환된 버전을 사용합니다:

- **tiny**: ~39MB - 매우 빠른 처리, 기본적인 정확도
- **base**: ~142MB - 균형잡힌 속도와 정확도
- **small**: ~466MB - 높은 정확도
- **medium**: ~1.5GB - 매우 높은 정확도, 다국어 지원

모델 파일은 `models/` 디렉토리에 저장되며, HuggingFace에서 다운로드할 수 있습니다.

## API 사용 예시

### 1. 로컬 파일 전사 (개발/테스트용)

```bash
# 영어 음성 파일
curl -X POST 'http://localhost:3000/transcribe/local?file_path=audios/250739_528161682_151602.mp3&language=en'

# 한국어 음성 파일
curl -X POST 'http://localhost:3000/transcribe/local?file_path=audios/korean_audio.mp3&language=ko'
```

### 2. URL에서 음성 다운로드 후 전사

```bash
curl -X POST 'http://localhost:3000/transcribe?audio_url=https://example.com/audio.mp3&language=ko'
```

### 3. 파일 업로드 전사

```bash
curl -X POST http://localhost:3000/transcribe/upload \
  -F 'file=@local_audio.mp3' \
  -F 'language=ko'
```

## 응답 형식

```json
{
  "text": "전체 전사된 텍스트",
  "language": "ko",
  "segments": [
    {
      "start": 0.0,
      "end": 2.5,
      "text": "첫 번째 세그먼트"
    },
    {
      "start": 2.5,
      "end": 5.0,
      "text": "두 번째 세그먼트"
    }
  ]
}
```

## 성능 최적화

### M1 Mac 최적화

1. **네이티브 ARM64 컴파일**
   - `.cargo/config.toml`에 정의된 최적화 플래그
   - `target-cpu=native`로 M1 칩 최적화

2. **병렬 처리**
   - Tokio 비동기 런타임으로 동시 요청 처리
   - 모델은 한 번만 로드하여 메모리 효율성 확보

3. **임시 파일 관리**
   - 자동 정리되는 임시 파일 사용
   - 처리 완료 후 즉시 정리

## 트러블슈팅

### 1. whisper.cpp 실행파일을 찾을 수 없는 경우

```bash
# HomeBrew로 설치된 패키지 확인
brew list | grep whisper

# 실행파일 위치 확인
which whisper-cli
which whisper

# 환경 변수로 경로 지정
export WHISPER_CPP_PATH="/opt/homebrew/bin/whisper-cli"
```

### 2. 모델 파일 오류

```bash
# 모델 파일 확인
ls -la models/

# 모델 재다운로드
./build-setup.sh
```

### 3. FFmpeg 관련 오류

```bash
# FFmpeg 설치 확인
ffmpeg -version

# 재설치
brew reinstall ffmpeg
```

## 개발 환경 설정

1. **Rust 설치**
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   rustup update
   ```

2. **의존성 설치**
   ```bash
   ./build-setup.sh
   ```

3. **개발 서버 실행**
   ```bash
   cargo run
   ```

4. **릴리즈 빌드**
   ```bash
   cargo build --release
   ```

## 사용되지 않는 파일들

현재 프로젝트에서 실제로 사용되지 않는 파일들:

### 1. whisper.cpp/ 디렉토리
- **상태**: 전체 whisper.cpp 소스코드가 포함되어 있지만 사용하지 않음
- **이유**: HomeBrew로 설치한 `whisper-cli`를 사용
- **크기**: 약 550+ 파일
- **정리 방법**: 
  ```bash
  # whisper.cpp 디렉토리 삭제
  rm -rf whisper.cpp/
  ```

### 2. src/services/python_whisper_service.rs
- **상태**: Python whisper 대체 서비스로 작성되었지만 사용되지 않음
- **이유**: `mod.rs`에서 export하지 않고, 어디에서도 import하지 않음
- **정리 방법**:
  ```bash
  # Python whisper 서비스 파일 삭제
  rm src/services/python_whisper_service.rs
  ```

### 3. target/ 디렉토리
- **상태**: 컴파일된 바이너리와 빌드 아티팩트
- **이유**: 빌드 결과물이므로 git 저장소에 포함되지 않아야 함
- **.gitignore에 추가**:
  ```
  target/
  Cargo.lock
  ```

### 4. 기타 정리 대상
- `audios/*.mp3.json` 파일들 - 테스트 결과 파일인 경우 정리 가능
- `.DS_Store` - macOS 시스템 파일

## 정리 후 프로젝트 구조

```
rust-candle-stt/
├── src/
│   ├── main.rs              # 서버 진입점
│   ├── lib.rs               # 라이브러리 모듈
│   ├── config.rs            # 환경 설정
│   ├── models.rs            # 데이터 모델
│   ├── handlers.rs          # HTTP 핸들러
│   ├── utils.rs             # 유틸리티
│   └── services/
│       ├── mod.rs           # 서비스 모듈
│       └── whisper_service.rs  # whisper.cpp 서비스
├── models/                  # Whisper 모델 파일
│   └── ggml-base.bin
├── audios/                  # 테스트 오디오 파일
├── Cargo.toml              # Rust 프로젝트 설정
├── build-setup.sh          # 환경 설정 스크립트
├── test-script.sh          # 테스트 스크립트
├── README.md               # 프로젝트 문서
└── how-to-work.md          # 동작 방식 설명

```

## 향후 개선사항

1. **whisper.cpp 소스 빌드 통합**
   - HomeBrew 의존성 제거
   - 프로젝트 내에서 직접 빌드

2. **스트리밍 지원**
   - 실시간 음성 스트림 처리
   - WebSocket 지원

3. **GPU 가속**
   - Metal Performance Shaders 활용
   - 더 빠른 처리 속도

4. **다중 모델 지원**
   - 동적 모델 로딩
   - 요청별 모델 선택
