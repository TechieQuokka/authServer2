use axum::{
    extract::State,
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::{
    crypto::{aes_crypto, decode_base64, rsa_crypto},
    db::{insert_data_log, upsert_user, DbPool},
    session::SessionManager,
    AppState,
};

// ============================================================================
// /connect endpoint - Public Key 전송
// ============================================================================

#[derive(Serialize)]
pub struct ConnectResponse {
    pub public_key: String,
}

pub async fn connect_handler(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ConnectResponse>, StatusCode> {
    let public_key_pem = rsa_crypto::public_key_to_pem(&state.rsa_keys.public_key)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(ConnectResponse {
        public_key: public_key_pem,
    }))
}

// ============================================================================
// /login endpoint - Google OAuth 정보 수신 및 세션 생성
// ============================================================================

#[derive(Deserialize)]
pub struct LoginRequest {
    pub encrypted_aes_key: String, // Base64 encoded RSA encrypted AES key
    pub encrypted_user_info: String, // Base64 encoded AES encrypted user info
}

#[derive(Deserialize)]
pub struct UserInfo {
    pub google_id: String,
    pub email: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub session_id: String,
    pub message: String,
}

pub async fn login_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, StatusCode> {
    // 1. RSA로 암호화된 AES 키 복호화
    let encrypted_aes_key = decode_base64(&payload.encrypted_aes_key)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let aes_key = rsa_crypto::decrypt_with_private_key(
        &state.rsa_keys.private_key,
        &encrypted_aes_key,
    )
    .map_err(|_| StatusCode::BAD_REQUEST)?;

    // 2. AES로 암호화된 사용자 정보 복호화
    let encrypted_user_info = decode_base64(&payload.encrypted_user_info)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let user_info_bytes = aes_crypto::decrypt(&aes_key, &encrypted_user_info)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let user_info: UserInfo = serde_json::from_slice(&user_info_bytes)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    // 3. 데이터베이스에 사용자 저장 또는 업데이트
    let user = upsert_user(
        &state.db_pool,
        &user_info.google_id,
        &user_info.email,
        &user_info.name,
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    // 4. 세션 생성
    let session_id = state.session_manager.create_session(user.id, aes_key).await;

    Ok(Json(LoginResponse {
        session_id,
        message: "Login successful".to_string(),
    }))
}

// ============================================================================
// /data endpoint - 데이터 수신 및 로깅
// ============================================================================

#[derive(Deserialize)]
pub struct DataRequest {
    pub session_id: String,
    pub encrypted_data: String, // Base64 encoded AES encrypted data
    pub data_type: String,
}

#[derive(Serialize)]
pub struct DataResponse {
    pub message: String,
}

pub async fn data_handler(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<DataRequest>,
) -> Result<Json<DataResponse>, StatusCode> {
    // 1. 세션 확인
    let session = state
        .session_manager
        .get_session(&payload.session_id)
        .await
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // 2. AES로 암호화된 데이터 복호화
    let encrypted_data = decode_base64(&payload.encrypted_data)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let decrypted_data = aes_crypto::decrypt(&session.aes_key, &encrypted_data)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    let data_content = String::from_utf8(decrypted_data)
        .map_err(|_| StatusCode::BAD_REQUEST)?;

    // 3. 데이터베이스에 로그 저장
    insert_data_log(
        &state.db_pool,
        session.user_id,
        &payload.data_type,
        &data_content,
    )
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(DataResponse {
        message: "Data received and logged".to_string(),
    }))
}
