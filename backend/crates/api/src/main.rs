//! IT Park o'quv markazi — REST API.
//!
//! Ishga tushirish: `cargo run -p api` (backend/.env dan sozlamalarni o'qiydi).

mod auth;
mod config;
mod domain;
mod error;
mod jobs;
mod modules;
mod state;

use std::{sync::Arc, time::Duration};

use axum::http::{HeaderValue, Method, header};
use sqlx::postgres::PgPoolOptions;
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

use crate::{auth::hash_password, config::Config, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "api=info,tower_http=info".into()),
        )
        .init();

    let cfg = Config::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await?;
    sqlx::migrate!("../../migrations").run(&db).await?;
    tracing::info!("migratsiyalar bajarildi");

    let state = AppState {
        db,
        cfg: Arc::new(cfg),
    };
    bootstrap_owner(&state).await?;
    jobs::spawn(state.clone());

    let cors = CorsLayer::new()
        .allow_origin(
            state
                .cfg
                .cors_origins
                .iter()
                .filter_map(|o| o.parse::<HeaderValue>().ok())
                .collect::<Vec<_>>(),
        )
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE]);

    let app = modules::router()
        .with_state(state.clone())
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&state.cfg.bind_addr).await?;
    tracing::info!("API: http://{}", state.cfg.bind_addr);
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

/// Bazada owner bo'lmasa — OWNER_PHONE / OWNER_PASSWORD dan yaratadi
async fn bootstrap_owner(st: &AppState) -> anyhow::Result<()> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persons WHERE role = 'owner' AND deleted_at IS NULL)",
    )
    .fetch_one(&st.db)
    .await?;
    if exists {
        return Ok(());
    }
    let (Some(phone), Some(pass)) = (&st.cfg.owner_phone, &st.cfg.owner_password) else {
        tracing::warn!("Owner yo'q: OWNER_PHONE va OWNER_PASSWORD ni .env da bering");
        return Ok(());
    };
    let hash = hash_password(pass).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    sqlx::query(
        "INSERT INTO persons (full_name, phone, role, password_hash) VALUES ($1, $2, 'owner', $3)",
    )
    .bind(&st.cfg.owner_name)
    .bind(modules::persons::normalize_phone(phone))
    .bind(hash)
    .execute(&st.db)
    .await?;
    tracing::info!("Owner yaratildi: {phone}");
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("to'xtatilmoqda...");
}
