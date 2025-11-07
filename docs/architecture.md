# 인증 서버 아키텍처 문서

## 1. 프로젝트 개요

### 1.1 목적

Google OAuth 2.0 연동 기반의 로그인 시스템 서버 구현

### 1.2 핵심 기능

- RSA 비대칭 암호화 기반 초기 연결 보안
- Google OAuth 2.0 인증 정보 수신 및 처리
- 자동 회원가입 및 로그인
- AES 대칭키 암호화 기반 세션 관리
- 사용자 데이터 로깅

### 1.3 기술 스택

- **언어**: Rust
- **데이터베이스**: PostgreSQL
- **암호화**:
  - RSA (비대칭 암호화)
  - AES (대칭 암호화)

---

## 2. 보안 아키텍처

### 2.1 암호화 키 관리

#### RSA 키페어 (서버 전역)

- **Private Key**: 서버에 단 하나만 존재

  - 파일 위치: `프로젝트루트/private_key.pem`
  - 최초 1회만 생성, 이후 재사용
  - 클라이언트 데이터 복호화에 사용

- **Public Key**: 서버에 단 하나만 존재
  - Private Key와 쌍을 이루는 단일 Public Key
  - 모든 클라이언트에게 동일한 Public Key 제공
  - 클라이언트 측에서 데이터 암호화에 사용

#### AES 대칭키

- **관리 방식**: 환경변수 또는 설정파일에서 로드
- **용도**: GUID(세션 토큰) 암호화/복호화
- **공유**: 클라이언트 개발자와 사전 협의하여 동일한 키 사용
- **주의**: 클라이언트에 직접 전송하지 않음

### 2.2 보안 프로토콜 흐름

```
[클라이언트]                           [서버]
     |                                   |
     |  (0) 연결 요청                     |
     |---------------------------------->|
     |                                   |
     |  Public Key 보유 여부 확인         |
     |<----------------------------------|
     |                                   |
     |  없음 응답                         |
     |---------------------------------->|
     |                                   |
     |  RSA Public Key 전송               |
     |<----------------------------------|
     |  (클라이언트는 이를 저장)            |
     |                                   |
     |  (1-2) Google OAuth 인증 (클라측)  |
     |  - 사용자 정보 획득                |
     |                                   |
     |  (3.1) 로그인 요청                 |
     |  - 사용자 정보를 Public Key로      |
     |    RSA 암호화                      |
     |---------------------------------->|
     |                                   | (3.1) Private Key로 복호화
     |                                   |
     |                                   | (3.2) 세션 생성
     |                                   | - GUID 생성
     |                                   | - HashMap에 저장
     |                                   |   Key: GUID
     |                                   |   Value: 사용자 정보
     |                                   |
     |                                   | (3.3) DB 확인
     |                                   | - ID(i128) 기준 중복 체크
     |                                   | - 신규: 자동 가입
     |                                   | - 기존: 로그인 처리
     |                                   |
     |  세션 토큰 전송                     |
     |  - GUID를 AES로 암호화             |
     |<----------------------------------|
     |                                   |
     |  (AES로 복호화하여 GUID 획득)       |
     |                                   |
     |  (3.4) 이후 모든 요청               |
     |  - {GUID + 데이터}                |
     |  - Public Key로 RSA 암호화         |
     |---------------------------------->|
     |                                   | - Private Key로 복호화
     |                                   | - GUID로 세션 검증
     |                                   | - 데이터 처리 및 로깅
```

---

## 3. 데이터베이스 스키마

### 3.1 사용자 정보 테이블 (users)

| 컬럼명          | 타입      | 제약조건      | 설명                                  |
| --------------- | --------- | ------------- | ------------------------------------- |
| id              | i128      | PRIMARY KEY   | Google OAuth ID를 128비트 정수로 변환 |
| name            | VARCHAR   | NOT NULL      | 사용자 이름                           |
| email           | VARCHAR   | NOT NULL      | 사용자 이메일                         |
| profile_picture | TEXT      | NOT NULL      | 프로필 사진 URL                       |
| created_at      | TIMESTAMP | DEFAULT NOW() | 가입 일시                             |

**인덱스**:

- PRIMARY KEY: `id`
- INDEX: `email` (검색 최적화)

**특징**:

- ID 기준 중복 가입 방지
- 신규 사용자 자동 INSERT
- 기존 사용자는 조회만 수행

### 3.2 데이터 로그 테이블 (data_table)

| 컬럼명    | 타입        | 제약조건      | 설명                         |
| --------- | ----------- | ------------- | ---------------------------- |
| log_id    | SERIAL      | PRIMARY KEY   | 자동 증가 로그 ID            |
| guid      | VARCHAR(36) | NOT NULL      | 세션 GUID (유저 추적용)      |
| data      | TEXT        | NOT NULL      | 클라이언트로부터 받은 데이터 |
| timestamp | TIMESTAMP   | DEFAULT NOW() | 데이터 수신 시각             |

**인덱스**:

- PRIMARY KEY: `log_id`
- INDEX: `guid` (유저별 로그 조회)
- INDEX: `timestamp` (시간순 정렬)

**특징**:

- 테스트 목적의 단순 데이터 로깅
- 모든 유저의 데이터를 GUID로 구분하여 저장

---

## 4. 세션 관리

### 4.1 메모리 기반 세션 (HashMap)

```rust
// 의사 코드
HashMap<String, UserInfo> sessions;

struct UserInfo {
    id: i128,
    name: String,
    email: String,
    profile_picture: String,
}
```

### 4.2 세션 생명주기

- **생성**: 로그인 성공 시 (3.2 단계)
- **저장**: 서버 메모리 (HashMap)
- **소멸**: 서버 재시작 시 모든 세션 삭제
- **검증**: 클라이언트 요청 시 GUID로 세션 존재 여부 확인

### 4.3 GUID 생성 및 관리

- **형식**: UUID v4 권장
- **암호화**: AES 대칭키로 암호화하여 클라이언트 전송
- **용도**:
  - 세션 식별자
  - 데이터 로그 테이블의 유저 추적 키

---

## 5. API 엔드포인트 (예상)

### 5.1 연결 및 키 교환

#### `POST /connect`

**요청**:

```json
{
  "has_public_key": false
}
```

**응답** (Public Key 없는 경우):

```json
{
  "public_key": "-----BEGIN PUBLIC KEY-----\n...\n-----END PUBLIC KEY-----"
}
```

**응답** (Public Key 있는 경우):

```json
{
  "status": "ok"
}
```

### 5.2 로그인

#### `POST /login`

**요청**:

```
RSA 암호화된 바이너리 데이터
(복호화 후 JSON):
{
  "id": "123456789012345678901234567890123456",  // String으로 전송
  "name": "홍길동",
  "email": "hong@example.com",
  "profile_picture": "https://example.com/profile.jpg"
}
```

**응답**:

```
AES 암호화된 GUID
(복호화 후): "550e8400-e29b-41d4-a716-446655440000"
```

### 5.3 데이터 전송

#### `POST /data`

**요청**:

```
RSA 암호화된 바이너리 데이터
(복호화 후 JSON):
{
  "guid": "550e8400-e29b-41d4-a716-446655440000",
  "data": "테스트 데이터"
}
```

**응답**:

```json
{
  "status": "success",
  "message": "데이터가 로깅되었습니다."
}
```

---

## 6. 처리 흐름 상세

### 6.1 초기 연결 (Phase 0)

1. 클라이언트가 서버에 연결 요청
2. 서버는 임시 연결 수립
3. 서버가 클라이언트에게 Public Key 보유 여부 확인
4. 클라이언트 응답:
   - **없음**: 서버의 Public Key 전송
   - **있음**: 확인 신호만 전송

### 6.2 Google OAuth 인증 (Phase 1-2)

- **처리 주체**: 클라이언트
- **서버 역할**: 없음 (OAuth 프로세스 직접 관여 안 함)
- **결과**: 클라이언트가 다음 정보 획득
  - Google ID (String → i128 변환 필요)
  - 이름
  - 이메일
  - 프로필 사진 URL

### 6.3 로그인 처리 (Phase 3)

#### 3.1 암호화 전송

```
클라이언트 측:
1. Google OAuth에서 받은 사용자 정보
2. 서버 Public Key로 RSA 암호화
3. 암호화된 데이터를 서버로 전송

서버 측:
1. Private Key로 RSA 복호화
2. 사용자 정보 추출
```

#### 3.2 세션 생성

```rust
// 의사 코드
let guid = generate_uuid_v4();
let user_info = decrypt_with_rsa(encrypted_data);

sessions.insert(guid.clone(), user_info.clone());
```

#### 3.3 DB 처리

```sql
-- ID 존재 여부 확인
SELECT * FROM users WHERE id = ?;

-- 신규 사용자: INSERT
INSERT INTO users (id, name, email, profile_picture)
VALUES (?, ?, ?, ?);

-- 기존 사용자: 조회만 수행 (별도 UPDATE 없음)
```

#### 3.4 세션 토큰 전송

```
서버 측:
1. GUID를 AES 대칭키로 암호화
2. 암호화된 GUID를 클라이언트로 전송

클라이언트 측:
1. AES 대칭키로 복호화
2. GUID 획득 및 저장
```

### 6.4 이후 통신 (Phase 3.4+)

#### 클라이언트 요청

```
1. GUID + 실제 데이터를 JSON으로 구성
2. 서버 Public Key로 RSA 암호화
3. 암호화된 데이터 전송
```

#### 서버 처리

```rust
// 의사 코드
let decrypted = decrypt_with_rsa(encrypted_request);
let request = parse_json(decrypted);

// 세션 검증
if !sessions.contains_key(&request.guid) {
    return error("Invalid session");
}

// 데이터 로깅
insert_into_data_table(request.guid, request.data);
```

---

## 7. 환경 설정

### 7.1 환경 변수 (예시)

```env
# PostgreSQL 연결 정보
DATABASE_URL=postgres://user:password@localhost:5432/authdb

# AES 대칭키 (Base64 인코딩)
AES_SECRET_KEY=your_base64_encoded_aes_key_here

# 서버 설정
SERVER_HOST=0.0.0.0
SERVER_PORT=8080

# RSA 키 파일 경로
PRIVATE_KEY_PATH=./private_key.pem
```

### 7.2 설정 파일 (config.toml - 선택사항)

```toml
[server]
host = "0.0.0.0"
port = 8080

[database]
url = "postgres://user:password@localhost:5432/authdb"
max_connections = 10

[security]
aes_key = "your_aes_key"
private_key_path = "./private_key.pem"
```

---

## 8. 보안 고려사항

### 8.1 암호화

- ✅ RSA 2048비트 이상 사용 권장
- ✅ AES-256 사용 권장
- ✅ Private Key 파일 권한: 600 (소유자만 읽기/쓰기)
- ⚠️ AES 키는 환경변수로 관리, 코드에 하드코딩 금지

### 8.2 세션 관리

- ⚠️ 메모리 기반 세션은 서버 재시작 시 소멸
- ⚠️ 다중 서버 환경 미지원 (현재 설계)
- 💡 추후 Redis 등 외부 세션 저장소 고려 가능

### 8.3 데이터베이스

- ✅ ID(i128)는 NUMERIC(39) 또는 BYTEA로 저장
- ✅ SQL Injection 방지: Prepared Statement 사용
- ✅ 비밀번호 미저장 (Google OAuth 사용)

### 8.4 네트워크

- ⚠️ HTTPS/TLS 사용 권장 (프로덕션 환경)
- ⚠️ Rate Limiting 고려 (DDoS 방지)

---

## 9. 제한사항

### 9.1 현재 버전 제약

- 단일 서버 환경만 지원
- 메모리 기반 세션 (영속성 없음)
- 테스트 목적의 단순 데이터 로깅

### 9.2 확장성 고려사항

- 다중 서버 배포 시 세션 동기화 필요
- 로드 밸런서 도입 시 Sticky Session 또는 공유 세션 저장소 필요
- 데이터 로그 테이블 파티셔닝 (대용량 데이터 처리 시)

---

## 10. 데이터 타입 변환

### 10.1 Google ID → i128 변환

```rust
// 예시 코드
fn google_id_to_i128(id_str: &str) -> Result<i128, ParseError> {
    // Google ID는 최대 21자리 숫자 문자열
    // i128은 최대 39자리까지 표현 가능
    id_str.parse::<i128>()
}
```

### 10.2 PostgreSQL 저장

```sql
-- NUMERIC 타입 사용 (정확한 숫자 표현)
CREATE TABLE users (
    id NUMERIC(39) PRIMARY KEY,
    -- 또는
    -- id BYTEA PRIMARY KEY (16바이트 바이너리)
    ...
);
```

---

## 11. 테스트 시나리오

### 11.1 정상 플로우

1. 클라이언트 연결 → Public Key 수신
2. Google OAuth 인증 (클라이언트)
3. 로그인 요청 → 자동 가입 → GUID 수신
4. 데이터 전송 → 로그 테이블 저장 확인
5. 동일 ID로 재로그인 → 기존 사용자 확인

### 11.2 예외 처리

- 잘못된 RSA 암호화 데이터
- 유효하지 않은 GUID
- 중복 ID 처리 (이미 가입된 사용자)
- DB 연결 실패
- Private Key 파일 누락

---

## 12. 디렉토리 구조 (예상)

```
authServer2/
├── Cargo.toml
├── private_key.pem          # RSA Private Key (gitignore!)
├── .env                     # 환경 변수 (gitignore!)
├── docs/
│   └── architecture.md      # 본 문서
├── src/
│   ├── main.rs
│   ├── config.rs            # 설정 로드
│   ├── crypto/
│   │   ├── mod.rs
│   │   ├── rsa.rs           # RSA 암호화/복호화
│   │   └── aes.rs           # AES 암호화/복호화
│   ├── db/
│   │   ├── mod.rs
│   │   ├── models.rs        # 데이터 모델
│   │   └── queries.rs       # SQL 쿼리
│   ├── session/
│   │   ├── mod.rs
│   │   └── manager.rs       # 세션 관리 HashMap
│   └── handlers/
│       ├── mod.rs
│       ├── connect.rs       # /connect 엔드포인트
│       ├── login.rs         # /login 엔드포인트
│       └── data.rs          # /data 엔드포인트
└── migrations/              # DB 마이그레이션
    ├── 001_create_users.sql
    └── 002_create_data_table.sql
```

---

## 13. 향후 개선 사항

### 13.1 보안 강화

- [ ] HTTPS/TLS 적용
- [ ] JWT 기반 토큰 인증 고려
- [ ] Refresh Token 메커니즘
- [ ] Rate Limiting 구현

### 13.2 확장성

- [ ] Redis 기반 세션 저장소
- [ ] 다중 서버 배포 지원
- [ ] 로드 밸런싱 대응

### 13.3 기능 추가

- [ ] 로그아웃 API
- [ ] 사용자 정보 수정 API
- [ ] 회원 탈퇴 API
- [ ] 데이터 조회 API (GUID 기반)

### 13.4 모니터링

- [ ] 로깅 시스템 (slog, tracing)
- [ ] 메트릭 수집 (Prometheus)
- [ ] 헬스 체크 엔드포인트

---

## 부록 A: 용어 정리

- **GUID**: Globally Unique Identifier, 세션 식별자로 사용되는 UUID
- **RSA**: 비대칭 암호화 알고리즘, Public/Private Key 쌍 사용
- **AES**: 대칭 암호화 알고리즘, 단일 Secret Key 사용
- **OAuth 2.0**: 인증 프로토콜, Google 계정으로 로그인
- **i128**: 128비트 부호있는 정수 타입 (Rust)
- **HashMap**: 키-값 저장 자료구조, 메모리 기반 세션 저장

## 부록 B: 참고 자료

- [RSA 암호화 알고리즘](<https://en.wikipedia.org/wiki/RSA_(cryptosystem)>)
- [AES 암호화 표준](https://en.wikipedia.org/wiki/Advanced_Encryption_Standard)
- [Google OAuth 2.0](https://developers.google.com/identity/protocols/oauth2)
- [PostgreSQL 공식 문서](https://www.postgresql.org/docs/)
- [Rust 공식 문서](https://doc.rust-lang.org/)
