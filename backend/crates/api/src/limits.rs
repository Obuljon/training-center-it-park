//! Limitlar: chat (IP + sessiya), login (IP + login) va chatbot'ning kunlik LLM hisoblagichi.
//!
//! Asosiy joy — **Redis** (`REDIS_URL`, default `redis://127.0.0.1:6379`): API qayta ishga tushsa ham
//! hisoblagichlar saqlanadi, bir nechta API nusxasi bitta limitni bo'lishadi. Kalitlar TTL bilan
//! (`INCR` + `EXPIRE`, bitta Lua skriptida — atomar, Redis 6 bilan ham ishlaydi).
//!
//! Redis ulanmasa yoki javob bermasa — avtomatik **xotiradagi** limiter'ga o'tadi (bitta nusxa uchun),
//! log'ga bir marta ogohlantirish yoziladi. Kunlik LLM hisoblagichi bu holatda PostgreSQL'da
//! (`chat_usage`) yuritiladi.
//!
//! Kalitlarda telefon/login ochiq yozilmaydi — xeshlanadi.

use std::{
    hash::{Hash, Hasher},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use chrono::NaiveDate;
use redis::{AsyncCommands, Script, aio::ConnectionManager};

use crate::domain::rate_limit::RateLimiter;

const PREFIX: &str = "tc";
const REDIS_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// Chatbot: daqiqasiga `CHAT_RATE_LIMIT` ta xabar (IP va sessiya alohida)
    Chat,
    /// Panelga kirish: 5 daqiqada 10 ta urinish (IP + login birga)
    Login,
    /// Telegram akkauntni ulash: 10 daqiqada 8 ta urinish (foydalanuvchi bo'yicha)
    Telegram,
    /// Landing: yangi tashrif yozuvi ochish (IP bo'yicha; markaz Wi-Fi'si uchun keng)
    Visit,
    /// Email kod yuborish: soatiga 10 ta (foydalanuvchi bo'yicha)
    Email,
    /// Bitta sessiyadan barcha so'rovlar
    Session,
    /// Kirmagan so'rovlar (IP bo'yicha)
    Anon,
    /// Bitta IP'dan jami (markaz Wi-Fi'si uchun keng)
    Ip,
    /// AI, audio va fayl amallari (foydalanuvchi bo'yicha)
    Heavy,
}

pub const TELEGRAM_LIMIT: u32 = 8;
pub const TELEGRAM_WINDOW: Duration = Duration::from_secs(600);
pub const LOGIN_LIMIT: u32 = 10;
pub const LOGIN_WINDOW: Duration = Duration::from_secs(300);
pub const VISIT_LIMIT: u32 = 120;
pub const VISIT_WINDOW: Duration = Duration::from_secs(600);
pub const EMAIL_LIMIT: u32 = 10;
pub const EMAIL_WINDOW: Duration = Duration::from_secs(3600);
pub const CHAT_WINDOW: Duration = Duration::from_secs(60);
pub const SESSION_LIMIT: u32 = 100;
pub const ANON_LIMIT: u32 = 200;
pub const IP_LIMIT: u32 = 1000;
pub const HEAVY_LIMIT: u32 = 15;
pub const MINUTE: Duration = Duration::from_secs(60);

impl Policy {
    fn name(self) -> &'static str {
        match self {
            Policy::Chat => "chat",
            Policy::Login => "login",
            Policy::Telegram => "telegram",
            Policy::Visit => "visit",
            Policy::Email => "email",
            Policy::Session => "session",
            Policy::Anon => "anon",
            Policy::Ip => "ip",
            Policy::Heavy => "heavy",
        }
    }
}

/// Har bir kalit uchun: c = INCR; c == 1 bo'lsa EXPIRE. Natija — hisoblagichlar ro'yxati.
const HIT_SCRIPT: &str = r"
local out = {}
for i, k in ipairs(KEYS) do
  local c = redis.call('INCR', k)
  if c == 1 then redis.call('EXPIRE', k, ARGV[1]) end
  out[i] = c
end
return out";

/// SHA bir marta hisoblanadi; Redis'da `EVALSHA`, topilmasa avtomatik `EVAL`
static HIT: std::sync::LazyLock<Script> = std::sync::LazyLock::new(|| Script::new(HIT_SCRIPT));

pub struct Limits {
    redis: Option<ConnectionManager>,
    redis_warned: AtomicBool,
    chat_limit: u32,
    chat_mem: RateLimiter,
    login_mem: RateLimiter,
    telegram_mem: RateLimiter,
    visit_mem: RateLimiter,
    email_mem: RateLimiter,
    session_limit: u32,
    session_mem: RateLimiter,
    anon_mem: RateLimiter,
    ip_mem: RateLimiter,
    heavy_mem: RateLimiter,
}

/// Login/telefon kabi qiymatlarni kalitda ochiq saqlamaslik uchun (barqaror, sozlamasiz xesh)
pub fn fingerprint(s: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

impl Limits {
    /// `REDIS_URL` bo'yicha ulanadi; bo'lmasa — xotiradagi rejim (ogohlantirish bilan)
    pub async fn connect(redis_url: &str, chat_limit: u32) -> Self {
        let redis = match Self::try_connect(redis_url).await {
            Ok(c) => {
                tracing::info!("Redis ulandi — limitlar Redis'da saqlanadi");
                Some(c)
            }
            Err(e) => {
                tracing::warn!(error = %e, "Redis'ga ulanib bo'lmadi — limitlar API xotirasida ishlaydi");
                None
            }
        };
        let warned = AtomicBool::new(redis.is_none());
        Self::build(redis, warned, chat_limit)
    }

    /// Faqat xotira (testlar uchun)
    #[cfg(test)]
    pub fn in_memory(chat_limit: u32) -> Self {
        Self::build(None, AtomicBool::new(true), chat_limit)
    }

    fn build(redis: Option<ConnectionManager>, redis_warned: AtomicBool, chat_limit: u32) -> Self {
        Self {
            redis,
            redis_warned,
            chat_limit,
            chat_mem: RateLimiter::new(chat_limit, CHAT_WINDOW),
            login_mem: RateLimiter::new(LOGIN_LIMIT, LOGIN_WINDOW),
            telegram_mem: RateLimiter::new(TELEGRAM_LIMIT, TELEGRAM_WINDOW),
            visit_mem: RateLimiter::new(VISIT_LIMIT, VISIT_WINDOW),
            email_mem: RateLimiter::new(EMAIL_LIMIT, EMAIL_WINDOW),
            session_limit: SESSION_LIMIT,
            session_mem: RateLimiter::new(SESSION_LIMIT, MINUTE),
            anon_mem: RateLimiter::new(ANON_LIMIT, MINUTE),
            ip_mem: RateLimiter::new(IP_LIMIT, MINUTE),
            heavy_mem: RateLimiter::new(HEAVY_LIMIT, MINUTE),
        }
    }

    /// Sessiya limiti (`RATE_LIMIT_PER_MIN`)
    pub fn with_session_limit(mut self, limit: u32) -> Self {
        self.session_limit = limit;
        self.session_mem = RateLimiter::new(limit, MINUTE);
        self
    }

    async fn try_connect(url: &str) -> anyhow::Result<ConnectionManager> {
        let client = redis::Client::open(url)?;
        let cfg = redis::aio::ConnectionManagerConfig::new()
            .set_connection_timeout(Some(REDIS_TIMEOUT))
            .set_response_timeout(Some(REDIS_TIMEOUT))
            .set_number_of_retries(1);
        let mut conn = tokio::time::timeout(Duration::from_secs(2), ConnectionManager::new_with_config(client, cfg))
            .await
            .map_err(|_| anyhow::anyhow!("ulanish vaqti tugadi"))??;
        let _: String = redis::cmd("PING").query_async(&mut conn).await?;
        Ok(conn)
    }

    pub fn redis_connected(&self) -> bool {
        self.redis.is_some()
    }

    fn redis_failed(&self, e: &redis::RedisError) {
        if !self.redis_warned.swap(true, Ordering::Relaxed) {
            tracing::warn!(error = %e, "Redis javob bermadi — limitlar vaqtincha API xotirasida");
        }
    }

    fn redis_ok(&self) {
        if self.redis.is_some() && self.redis_warned.swap(false, Ordering::Relaxed) {
            tracing::info!("Redis qayta ishlayapti");
        }
    }

    fn limit_window(&self, p: Policy) -> (u32, Duration) {
        match p {
            Policy::Chat => (self.chat_limit, CHAT_WINDOW),
            Policy::Login => (LOGIN_LIMIT, LOGIN_WINDOW),
            Policy::Telegram => (TELEGRAM_LIMIT, TELEGRAM_WINDOW),
            Policy::Visit => (VISIT_LIMIT, VISIT_WINDOW),
            Policy::Email => (EMAIL_LIMIT, EMAIL_WINDOW),
            Policy::Session => (self.session_limit, MINUTE),
            Policy::Anon => (ANON_LIMIT, MINUTE),
            Policy::Ip => (IP_LIMIT, MINUTE),
            Policy::Heavy => (HEAVY_LIMIT, MINUTE),
        }
    }

    /// Har bir kalit bo'yicha urinish yozadi. `false` — biror kalit limitdan oshdi.
    pub async fn check(&self, p: Policy, keys: &[&str]) -> bool {
        let (limit, window) = self.limit_window(p);
        if let Some(conn) = &self.redis {
            let full: Vec<String> = keys.iter().map(|k| format!("{PREFIX}:rl:{}:{k}", p.name())).collect();
            let mut inv = HIT.prepare_invoke();
            for k in &full {
                inv.key(k);
            }
            inv.arg(window.as_secs());
            let mut conn = conn.clone();
            match inv.invoke_async::<Vec<i64>>(&mut conn).await {
                Ok(counts) => {
                    self.redis_ok();
                    return counts.iter().all(|c| *c <= i64::from(limit));
                }
                Err(e) => self.redis_failed(&e),
            }
        }
        match p {
            Policy::Chat => self.chat_mem.check(keys),
            Policy::Login => self.login_mem.check(keys),
            Policy::Telegram => self.telegram_mem.check(keys),
            Policy::Visit => self.visit_mem.check(keys),
            Policy::Email => self.email_mem.check(keys),
            Policy::Session => self.session_mem.check(keys),
            Policy::Anon => self.anon_mem.check(keys),
            Policy::Ip => self.ip_mem.check(keys),
            Policy::Heavy => self.heavy_mem.check(keys),
        }
    }

    fn llm_key(day: NaiveDate) -> String {
        format!("{PREFIX}:chat:llm:{day}")
    }

    /// Kunlik LLM kvotasidan bitta so'rov band qiladi (Redis). `None` — Redis yo'q, chaqiruvchi
    /// PostgreSQL'dagi hisoblagichdan foydalanadi.
    pub async fn reserve_llm(&self, day: NaiveDate, daily_limit: i32) -> Option<bool> {
        let conn = self.redis.as_ref()?;
        let mut conn = conn.clone();
        let key = Self::llm_key(day);
        // 2 kun TTL: kun almashganda eski kalit o'zi o'chadi
        let res: redis::RedisResult<Vec<i64>> = HIT
            .key(&key)
            .arg(2 * 86_400)
            .invoke_async(&mut conn)
            .await;
        match res {
            Ok(v) => {
                self.redis_ok();
                Some(v.first().copied().unwrap_or(i64::MAX) <= i64::from(daily_limit))
            }
            Err(e) => {
                self.redis_failed(&e);
                None
            }
        }
    }

    /// Bugungi LLM so'rovlari (Redis'dagi hisoblagich; limitdan oshgan urinishlar ham kiradi)
    pub async fn llm_used(&self, day: NaiveDate) -> Option<i64> {
        let mut conn = self.redis.as_ref()?.clone();
        conn.get::<_, Option<i64>>(Self::llm_key(day)).await.ok().map(|v| v.unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn memory_fallback_chat_and_login() {
        let l = Limits::in_memory(2);
        assert!(!l.redis_connected());
        assert!(l.check(Policy::Chat, &["ip:1", "s:a"]).await);
        assert!(l.check(Policy::Chat, &["ip:1", "s:a"]).await);
        assert!(!l.check(Policy::Chat, &["ip:1", "s:a"]).await);
        // Login limiti chat'dan mustaqil
        for _ in 0..LOGIN_LIMIT {
            assert!(l.check(Policy::Login, &["ip:1:u"]).await);
        }
        assert!(!l.check(Policy::Login, &["ip:1:u"]).await);
        assert!(l.check(Policy::Login, &["ip:1:boshqa"]).await);
        assert_eq!(l.reserve_llm(NaiveDate::MIN, 5).await, None, "Redis'siz — PostgreSQL hisoblagichi");
    }

    #[tokio::test]
    async fn unreachable_redis_falls_back() {
        // Hech narsa tinglamaydigan port
        let l = Limits::connect("redis://127.0.0.1:1", 1).await;
        assert!(!l.redis_connected());
        assert!(l.check(Policy::Chat, &["k"]).await);
        assert!(!l.check(Policy::Chat, &["k"]).await);
    }

    #[test]
    fn fingerprint_hides_value() {
        let f = fingerprint("+998901234567");
        assert_eq!(f.len(), 16);
        assert!(!f.contains("901234567"));
        assert_eq!(f, fingerprint("+998901234567"));
    }
}
