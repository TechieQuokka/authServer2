# AuthServer2

Rust 기반 인증 서버 - RSA/AES 암호화 및 Google OAuth 지원

## 개요

이 프로젝트는 클라이언트-서버 간 안전한 데이터 통신을 위한 테스트용 인증 서버입니다. RSA 및 AES 암호화를 사용하여 데이터를 보호하며, Google OAuth 정보를 처리합니다.

## 주요 기능

- **RSA 키 교환**: 서버의 Public Key를 클라이언트에게 전송
- **AES 암호화**: 세션별 AES 키를 사용한 데이터 암호화
- **Google OAuth**: Google 사용자 정보 처리 및 저장
- **세션 관리**: 메모리 기반 세션 관리
- **데이터 로깅**: 암호화된 데이터 수신 및 PostgreSQL 저장

## 기술 스택

- **Web Framework**: Axum 0.7
- **Database**: PostgreSQL (with SQLx)
- **Async Runtime**: Tokio
- **Cryptography**: RSA 0.9, AES-GCM 0.10
- **Serialization**: Serde, Serde JSON

## 프로젝트 구조

```
src/
├── main.rs        # 서버 진입점 및 라우터 설정
├── handlers.rs    # HTTP 엔드포인트 핸들러
├── crypto.rs      # RSA/AES 암호화 모듈
├── session.rs     # 세션 관리
└── db.rs          # 데이터베이스 연결 및 쿼리
```

## API 엔드포인트

### 1. GET /connect
서버의 RSA Public Key를 반환합니다.

**응답 예시:**
```json
{
  "public_key": "-----BEGIN PUBLIC KEY-----\n...\n-----END PUBLIC KEY-----"
}
```

### 2. POST /login
Google OAuth 정보를 받아 사용자를 등록하고 세션을 생성합니다.

**요청 바디:**
```json
{
  "encrypted_aes_key": "base64_encoded_rsa_encrypted_aes_key",
  "encrypted_user_info": "base64_encoded_aes_encrypted_user_info"
}
```

**응답 예시:**
```json
{
  "session_id": "uuid-v4-session-id",
  "message": "Login successful"
}
```

### 3. POST /data
세션 ID를 사용하여 암호화된 데이터를 수신하고 로깅합니다.

**요청 바디:**
```json
{
  "session_id": "uuid-v4-session-id",
  "encrypted_data": "base64_encoded_aes_encrypted_data",
  "data_type": "message"
}
```

**응답 예시:**
```json
{
  "message": "Data received and logged"
}
```

## 설치 및 실행

### 1. 사전 요구사항

- Rust 1.85+ (Edition 2024 지원)
- PostgreSQL 설치 및 실행 중
- Node.js (선택사항, 개발 도구용)

### 2. 환경 변수 설정

`.env` 파일을 프로젝트 루트에 생성하고 다음 내용을 입력하세요:

```env
DATABASE_URL=postgresql://postgres:yourpassword@localhost:5432/authserver
SERVER_HOST=127.0.0.1
SERVER_PORT=8080
RSA_KEY_SIZE=2048
SESSION_TIMEOUT=3600
```

### 3. 데이터베이스 생성

PostgreSQL에 데이터베이스를 생성합니다:

```sql
CREATE DATABASE authserver;
```

테이블은 서버 시작 시 자동으로 생성됩니다.

### 4. 빌드 및 실행

```bash
# 의존성 다운로드 및 빌드
cargo build

# 서버 실행
cargo run
```

서버가 성공적으로 시작되면 다음과 같은 메시지가 표시됩니다:
```
Server listening on 127.0.0.1:8080
```

## 데이터베이스 스키마

### users 테이블
```sql
CREATE TABLE users (
    id SERIAL PRIMARY KEY,
    google_id VARCHAR(255) UNIQUE NOT NULL,
    email VARCHAR(255) NOT NULL,
    name VARCHAR(255) NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
```

### data_logs 테이블
```sql
CREATE TABLE data_logs (
    id SERIAL PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    data_type VARCHAR(100) NOT NULL,
    data_content TEXT NOT NULL,
    received_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
```

## 보안 고려사항

이 프로젝트는 **테스트 목적**으로 작성되었습니다. 프로덕션 환경에서 사용하려면 다음 사항을 추가로 구현해야 합니다:

- HTTPS/TLS 지원
- 세션 만료 및 정리 로직
- Rate limiting
- 입력 검증 강화
- 로깅 및 모니터링
- CORS 정책 설정

## 라이센스

MIT License

## 개발자

TechieQuokka
