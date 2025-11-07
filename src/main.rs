mod crypto;
mod db;
mod handlers;
mod session;

use anyhow::Result;
use axum::{
    routing::{get, post},
    Router,
};
use std::sync::Arc;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crypto::rsa_crypto::RsaKeyPair;
use db::DbPool;
use handlers::{connect_handler, data_handler, login_handler};
use session::SessionManager;

// Application State
pub struct AppState {
    pub db_pool: DbPool,
    pub rsa_keys: RsaKeyPair,
    pub session_manager: SessionManager,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Load environment variables
    dotenvy::dotenv().ok();

    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "authserver2=debug,tower_http=debug,axum=trace".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Load configuration
    let database_url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env file");
    let server_host = std::env::var("SERVER_HOST")
        .unwrap_or_else(|_| "127.0.0.1".to_string());
    let server_port = std::env::var("SERVER_PORT")
        .unwrap_or_else(|_| "8080".to_string());
    let rsa_key_size: usize = std::env::var("RSA_KEY_SIZE")
        .unwrap_or_else(|_| "2048".to_string())
        .parse()
        .expect("RSA_KEY_SIZE must be a valid number");

    // Initialize database
    tracing::info!("Connecting to database...");
    let db_pool = db::init_db(&database_url).await?;
    tracing::info!("Database connected and tables created");

    // Generate RSA keys
    tracing::info!("Generating RSA keypair...");
    let rsa_keys = crypto::rsa_crypto::generate_keypair(rsa_key_size)?;
    tracing::info!("RSA keypair generated");

    // Initialize session manager
    let session_manager = SessionManager::new();

    // Create application state
    let state = Arc::new(AppState {
        db_pool,
        rsa_keys,
        session_manager,
    });

    // Build router
    let app = Router::new()
        .route("/connect", get(connect_handler))
        .route("/login", post(login_handler))
        .route("/data", post(data_handler))
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    // Start server
    let addr = format!("{}:{}", server_host, server_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app).await?;

    Ok(())
}
