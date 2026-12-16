use std::sync::Arc;

use chrono::{NaiveDate, NaiveTime};
use sqlx::PgPool;

use crate::{config::Config, domain::rate_limit::RateLimiter};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// Chatbot uchun: IP va sessiya bo'yicha daqiqalik limit (xotirada, bitta API nusxasi uchun)
    pub chat_limiter: Arc<RateLimiter>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new(db: PgPool, cfg: Config) -> anyhow::Result<Self> {
        let limit = cfg.chat.rate_limit_per_minute;
        Ok(Self {
            db,
            cfg: Arc::new(cfg),
            chat_limiter: Arc::new(RateLimiter::new(limit, std::time::Duration::from_secs(60))),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(45))
                .build()?,
        })
    }

    /// Markaz mahalliy vaqtidagi bugungi sana
    pub fn today(&self) -> NaiveDate {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).date_naive()
    }
    pub fn now_time(&self) -> NaiveTime {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).time()
    }
}
