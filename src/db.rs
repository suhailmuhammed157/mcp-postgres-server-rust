use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

// Creates the shared connection pool.
// PgPool is internally an Arc — cheap to clone and pass around.
// async fn because opening connections is I/O.
pub async fn create_pool() -> PgPool {
    // dotenvy::dotenv() loads .env into env vars — call it once at startup
    dotenvy::dotenv().ok();  // .ok() silences the error if .env doesn't exist

    let url = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set in .env");

    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&url)
        .await
        .expect("failed to connect to PostgreSQL")
}