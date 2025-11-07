use sqlx::{postgres::PgPoolOptions, Pool, Postgres};
use std::time::Duration;

pub type DbPool = Pool<Postgres>;

pub async fn init_db(database_url: &str) -> Result<DbPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
        .connect(database_url)
        .await?;

    // Create tables if they don't exist
    create_tables(&pool).await?;

    Ok(pool)
}

async fn create_tables(pool: &DbPool) -> Result<(), sqlx::Error> {
    // Create users table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id SERIAL PRIMARY KEY,
            google_id VARCHAR(255) UNIQUE NOT NULL,
            email VARCHAR(255) NOT NULL,
            name VARCHAR(255) NOT NULL,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create data_logs table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS data_logs (
            id SERIAL PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES users(id),
            data_type VARCHAR(100) NOT NULL,
            data_content TEXT NOT NULL,
            received_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
        )
        "#,
    )
    .execute(pool)
    .await?;

    Ok(())
}

// User model
#[derive(Debug, sqlx::FromRow)]
pub struct User {
    pub id: i32,
    pub google_id: String,
    pub email: String,
    pub name: String,
}

// Insert or get user
pub async fn upsert_user(
    pool: &DbPool,
    google_id: &str,
    email: &str,
    name: &str,
) -> Result<User, sqlx::Error> {
    let user = sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (google_id, email, name)
        VALUES ($1, $2, $3)
        ON CONFLICT (google_id)
        DO UPDATE SET email = $2, name = $3
        RETURNING id, google_id, email, name
        "#,
    )
    .bind(google_id)
    .bind(email)
    .bind(name)
    .fetch_one(pool)
    .await?;

    Ok(user)
}

// Insert data log
pub async fn insert_data_log(
    pool: &DbPool,
    user_id: i32,
    data_type: &str,
    data_content: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO data_logs (user_id, data_type, data_content)
        VALUES ($1, $2, $3)
        "#,
    )
    .bind(user_id)
    .bind(data_type)
    .bind(data_content)
    .execute(pool)
    .await?;

    Ok(())
}
