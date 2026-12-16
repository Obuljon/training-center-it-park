use std::sync::Arc;

use chrono::{NaiveDate, NaiveTime};
use sqlx::PgPool;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
}

impl AppState {
    /// Markaz mahalliy vaqtidagi bugungi sana
    pub fn today(&self) -> NaiveDate {
        chrono::Utc::now()
            .with_timezone(&self.cfg.timezone)
            .date_naive()
    }
    pub fn now_time(&self) -> NaiveTime {
        chrono::Utc::now().with_timezone(&self.cfg.timezone).time()
    }
}
