//! IT Park o'quv markazi — REST API.
//!
//! Ishga tushirish: `cargo run -p api` (backend/.env dan sozlamalarni o'qiydi).

mod auth;
mod config;
mod domain;
mod error;
mod i18n;
mod jobs;
mod limits;
mod modules;
mod secrets;
mod state;
mod storage;
mod tenant;
#[cfg(test)]
mod test_support;

use std::{net::SocketAddr, time::Duration};

use axum::http::{HeaderValue, Method, header};
use sqlx::postgres::PgPoolOptions;
use tower_http::{compression::CompressionLayer, cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::EnvFilter;

use crate::{auth::hash_password, config::Config, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "api=info,tower_http=info".into()))
        .init();

    let cfg = Config::from_env()?;
    let db = PgPoolOptions::new()
        .max_connections(20)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&cfg.database_url)
        .await?;
    sqlx::migrate!("../../migrations").run(&db).await?;
    tracing::info!("migratsiyalar bajarildi");

    let state = AppState::new(db, cfg).await?;
    bootstrap_owner(&state).await?;
    modules::lesson_audio::import_local(&state).await;
    jobs::spawn(state.clone());
    modules::lesson_audio::resume(&state).await;

    let cors = CorsLayer::new()
        .allow_origin(
            state
                .cfg
                .cors_origins
                .iter()
                .filter_map(|o| o.parse::<HeaderValue>().ok())
                .collect::<Vec<_>>(),
        )
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT_LANGUAGE]);

    let app = modules::router()
        .with_state(state.clone())
        // Accept-Language / ?lang= → xabarlar tili (uz | ru | en)
        .layer(axum::middleware::from_fn(i18n::lang_layer))
        .layer(cors)
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&state.cfg.bind_addr).await?;
    tracing::info!("API: http://{}", state.cfg.bind_addr);
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown()).await?;
    Ok(())
}

/// Bazada owner bo'lmasa default owner yaratadi: login `OWNER_LOGIN` (default "owner"),
/// parol `OWNER_PASSWORD` (default "owner12345"). Birinchi kirishda login va parol majburiy yangilanadi.
async fn bootstrap_owner(st: &AppState) -> anyhow::Result<()> {
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM persons WHERE role = 'owner' AND deleted_at IS NULL)")
            .fetch_one(&st.db)
            .await?;
    if exists {
        return Ok(());
    }
    let hash = hash_password(&st.cfg.owner_password).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    // Bir vaqtda bir nechta API nusxasi ishga tushsa ham owner bitta bo'ladi (persons_single_owner indeksi)
    let res = sqlx::query(
        "INSERT INTO persons (full_name, username, role, password_hash, must_change_password)
         VALUES ($1, $2, 'owner', $3, TRUE)",
    )
    .bind(&st.cfg.owner_name)
    .bind(&st.cfg.owner_login)
    .bind(hash)
    .execute(&st.db)
    .await;
    match res {
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
            tracing::info!("Owner boshqa nusxa tomonidan allaqachon yaratilgan");
            return Ok(());
        }
        r => {
            r?;
        }
    }
    tracing::warn!(
        login = %st.cfg.owner_login,
        "Default owner yaratildi. Panelga shu login va OWNER_PASSWORD bilan kiring — \
         birinchi kirishda login va parolni yangilash talab qilinadi."
    );
    Ok(())
}

async fn shutdown() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("to'xtatilmoqda...");
}
