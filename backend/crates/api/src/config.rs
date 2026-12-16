use chrono_tz::Tz;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub jwt_secret: String,
    pub jwt_ttl_hours: i64,
    pub timezone: Tz,
    pub center_name: String,
    /// Yo'qlamadan keyin necha daqiqa kutib xabar yuborish (o'qituvchi xatoni tuzatishga ulgurishi uchun)
    pub notify_delay_minutes: i64,
    pub cors_origins: Vec<String>,
    pub owner_phone: Option<String>,
    pub owner_password: Option<String>,
    pub owner_name: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Ok(Self {
            database_url: get("DATABASE_URL")
                .ok_or_else(|| anyhow::anyhow!("DATABASE_URL kerak"))?,
            bind_addr: get("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            jwt_secret: get("JWT_SECRET").ok_or_else(|| anyhow::anyhow!("JWT_SECRET kerak"))?,
            jwt_ttl_hours: get("JWT_TTL_HOURS")
                .and_then(|v| v.parse().ok())
                .unwrap_or(24),
            timezone: get("APP_TIMEZONE")
                .unwrap_or_else(|| "Asia/Tashkent".into())
                .parse()
                .map_err(|e| anyhow::anyhow!("APP_TIMEZONE noto'g'ri: {e}"))?,
            center_name: get("CENTER_NAME").unwrap_or_else(|| "IT Park o'quv markazi".into()),
            notify_delay_minutes: get("NOTIFY_DELAY_MINUTES")
                .and_then(|v| v.parse().ok())
                .unwrap_or(15),
            cors_origins: get("CORS_ORIGINS")
                .unwrap_or_else(|| "http://localhost:5173,http://localhost:3000".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            owner_phone: get("OWNER_PHONE"),
            owner_password: get("OWNER_PASSWORD"),
            owner_name: get("OWNER_NAME").unwrap_or_else(|| "Owner".into()),
        })
    }
}
