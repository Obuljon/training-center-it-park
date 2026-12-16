use chrono_tz::Tz;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub jwt_secret: String,
    pub jwt_ttl_hours: i64,
    pub timezone: Tz,
    pub center_name: String,
    pub center_name_ru: String,
    pub center_name_en: String,
    /// Yo'qlamadan keyin necha daqiqa kutib xabar yuborish (o'qituvchi xatoni tuzatishga ulgurishi uchun)
    pub notify_delay_minutes: i64,
    pub cors_origins: Vec<String>,
    /// Default owner (bazada owner bo'lmasa yaratiladi, birinchi kirishda login/parol majburiy yangilanadi)
    pub owner_login: String,
    pub owner_password: String,
    pub owner_name: String,
}

impl Config {
    pub fn center_name(&self, lang: crate::i18n::Lang) -> &str {
        match lang {
            crate::i18n::Lang::Uz => &self.center_name,
            crate::i18n::Lang::Ru => &self.center_name_ru,
            crate::i18n::Lang::En => &self.center_name_en,
        }
    }

    pub fn from_env() -> anyhow::Result<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        Ok(Self {
            database_url: get("DATABASE_URL").ok_or_else(|| anyhow::anyhow!("DATABASE_URL kerak"))?,
            bind_addr: get("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            jwt_secret: get("JWT_SECRET").ok_or_else(|| anyhow::anyhow!("JWT_SECRET kerak"))?,
            jwt_ttl_hours: get("JWT_TTL_HOURS").and_then(|v| v.parse().ok()).unwrap_or(24),
            timezone: get("APP_TIMEZONE")
                .unwrap_or_else(|| "Asia/Tashkent".into())
                .parse()
                .map_err(|e| anyhow::anyhow!("APP_TIMEZONE noto'g'ri: {e}"))?,
            center_name: get("CENTER_NAME").unwrap_or_else(|| "IT Park o'quv markazi".into()),
            center_name_ru: get("CENTER_NAME_RU").unwrap_or_else(|| "Учебный центр IT Park".into()),
            center_name_en: get("CENTER_NAME_EN").unwrap_or_else(|| "IT Park Training Center".into()),
            notify_delay_minutes: get("NOTIFY_DELAY_MINUTES").and_then(|v| v.parse().ok()).unwrap_or(15),
            cors_origins: get("CORS_ORIGINS")
                .unwrap_or_else(|| "http://localhost:5173,http://localhost:3000".into())
                .split(',')
                .map(|s| s.trim().to_string())
                .collect(),
            owner_login: get("OWNER_LOGIN").unwrap_or_else(|| "owner".into()).to_lowercase(),
            owner_password: get("OWNER_PASSWORD").unwrap_or_else(|| "owner12345".into()),
            owner_name: get("OWNER_NAME").unwrap_or_else(|| "Owner".into()),
        })
    }
}
