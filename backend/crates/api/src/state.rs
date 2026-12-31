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
    /// Audio yaratish: bir vaqtda bitta vazifa (ovoz servisini va AI limitini bosmaslik uchun)
    pub audio_gate: Arc<tokio::sync::Semaphore>,
    /// Fayllar (lokal papka yoki S3/R2)
    pub storage: crate::storage::Storage,
    /// Xat yuborish (email kod). `None` — SMTP sozlanmagan
    pub mail: Option<crate::mail::Mailer>,
    /// Admin agent chati: WebSocket biletlari va faol ulanishlar
    pub agent: Arc<crate::modules::agent::AgentHub>,
    /// AI kalitlar navbati (yuk taqsimlash va zaxira)
    pub pool: Arc<crate::modules::llm_pool::Pool>,
}

impl AppState {
    pub async fn new(db: PgPool, cfg: Config) -> anyhow::Result<Self> {
        let limits = Limits::connect(&cfg.redis_url, cfg.chat.rate_limit_per_minute)
            .await
            .with_session_limit(cfg.session_rate_limit);
        let storage = crate::storage::Storage::new(&cfg.storage)?;
        let mail = cfg.mail.as_ref().map(|m| crate::mail::Mailer::smtp(m, &cfg.center_name)).transpose()?;
        Ok(Self {
            db,
            storage,
            mail,
            cfg: Arc::new(cfg),
            limits: Arc::new(limits),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(45))
                .build()?,
            audio_gate: Arc::new(tokio::sync::Semaphore::new(1)),
            agent: Arc::default(),
            pool: Arc::default(),
        })
    }

    /// Markaz mahalliy vaqtidagi bugungi sana
    pub fn today(&self) -> NaiveDate {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).date_naive()
    }
    /// Markaz vaqt zonasidagi hozirgi sana va vaqt
    pub fn now_local(&self) -> chrono::NaiveDateTime {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).naive_local()
    }
    pub fn now_time(&self) -> NaiveTime {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).time()
    }
}

#[cfg(test)]
impl AppState {
    /// Haqiqiy (test) baza + xotiradagi limitlar
    pub fn for_test(db: PgPool) -> Self {
        let cfg = Config::for_test();
        Self {
            db,
            mail: None,
            storage: crate::storage::Storage::new(&cfg.storage).unwrap(),
            cfg: Arc::new(cfg),
            limits: Arc::new(Limits::in_memory(100)),
            http: reqwest::Client::new(),
            audio_gate: Arc::new(tokio::sync::Semaphore::new(1)),
            agent: Arc::default(),
            pool: Arc::default(),
        }
    }

    /// Sozlamasi o'zgartirilgan test holati (masalan, soxta ovoz servisi manzili)
    pub fn for_test_with(db: PgPool, cfg: Config) -> Self {
        Self { storage: crate::storage::Storage::new(&cfg.storage).unwrap(), cfg: Arc::new(cfg), ..Self::for_test(db) }
    }
}
