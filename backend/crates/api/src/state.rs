use std::sync::Arc;

use chrono::{NaiveDate, NaiveTime};
use sqlx::PgPool;

use crate::{config::Config, limits::Limits};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    /// Chat va login limitlari (Redis, bo'lmasa — xotira)
    pub limits: Arc<Limits>,
    pub http: reqwest::Client,
}

impl AppState {
    pub async fn new(db: PgPool, cfg: Config) -> anyhow::Result<Self> {
        let limits = Limits::connect(&cfg.redis_url, cfg.chat.rate_limit_per_minute).await;
        Ok(Self {
            db,
            cfg: Arc::new(cfg),
            limits: Arc::new(limits),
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

#[cfg(test)]
impl AppState {
    /// Haqiqiy (test) baza + xotiradagi limitlar
    pub fn for_test(db: PgPool) -> Self {
        Self {
            db,
            cfg: Arc::new(Config::for_test()),
            limits: Arc::new(Limits::in_memory(100)),
            http: reqwest::Client::new(),
        }
    }
}
