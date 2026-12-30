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
    /// Markaz kontaktlari (landing footer, chatbot). Bo'sh bo'lsa ko'rsatilmaydi.
    pub contacts: Contacts,
    pub chat: ChatConfig,
    /// API reverse proxy (Next rewrite, nginx) ortida bo'lsa — mijoz IP'si `X-Forwarded-For` dan olinadi
    /// Bitta sessiyadan daqiqalik API so'rovlari (`RATE_LIMIT_PER_MIN`)
    pub session_rate_limit: u32,
    pub trust_proxy: bool,
    /// Ota-onaga Telegram xabarnomalari yoqilganmi (TELEGRAM_ENABLED, default false).
    /// O'chiq bo'lsa ham yo'qlama xabarlarni navbatga yozaveradi — faqat yuborilmaydi.
    pub telegram_enabled: bool,
    /// Chat/login limitlari uchun (ixtiyoriy — ulanmasa xotiradagi limiter ishlaydi)
    pub redis_url: String,
    /// API kalitlarni shifrlash kaliti (SECRETS_KEY, bo'lmasa JWT_SECRET) — SHA-256
    pub secrets_key: [u8; 32],
    pub audio: AudioConfig,
    pub storage: StorageConfig,
    /// Xat yuborish; `None` — email kod himoyasi majburiy emas
    pub mail: Option<MailConfig>,
}

/// Dars audiosi: ovoz servisi (`tts/`) va tayyor fayllar joyi
#[derive(Clone, Debug)]
pub struct AudioConfig {
    pub tts_url: String,
    /// Ovoz servisi bilan umumiy sir (`X-TTS-Token`); bo'sh bo'lsa yuborilmaydi
    pub tts_token: Option<String>,
    /// Tayyor mp3 fayllar. Ovoz servisining `TTS_AUDIO_DIR` i bilan bir xil papka bo'lishi shart
    pub dir: std::path::PathBuf,
    /// Bitta dars matni (sarlavha bilan) uchun belgilar chegarasi
    pub max_chars: usize,
    /// Bitta markaz (tenant) uchun kuniga nechta yangi audio yaratish mumkin
    pub daily_limit: i64,
}

/// Fayl saqlash: `STORAGE_DRIVER=local` (standart) yoki `s3` (Cloudflare R2)
#[derive(Clone, Debug)]
pub struct StorageConfig {
    /// Lokal rejimda fayllar papkasi
    pub dir: std::path::PathBuf,
    /// `None` — lokal papka
    pub s3: Option<S3Config>,
}

#[derive(Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    pub public_bucket: String,
    pub private_bucket: String,
    /// Ochiq bucket'ning tashqi manzili (domen). Bo'sh bo'lsa suratlarni API o'zi uzatadi.
    pub public_url: Option<String>,
}

/// Kalitlar log'ga tushib qolmasin
impl std::fmt::Debug for S3Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3Config").field("endpoint", &self.endpoint).finish_non_exhaustive()
    }
}

fn storage_config(get: impl Fn(&str) -> Option<String>) -> anyhow::Result<StorageConfig> {
    let need = |k: &str| get(k).ok_or_else(|| anyhow::anyhow!("STORAGE_DRIVER=s3 uchun {k} kerak"));
    let s3 = match get("STORAGE_DRIVER").as_deref() {
        None | Some("local") => None,
        Some("s3") => Some(S3Config {
            endpoint: need("S3_ENDPOINT")?,
            region: get("S3_REGION").unwrap_or_else(|| "auto".into()),
            access_key: need("S3_ACCESS_KEY_ID")?,
            secret_key: need("S3_SECRET_ACCESS_KEY")?,
            public_bucket: need("S3_PUBLIC_BUCKET")?,
            private_bucket: need("S3_PRIVATE_BUCKET")?,
            public_url: get("S3_PUBLIC_URL").map(|u| u.trim_end_matches('/').to_string()),
        }),
        Some(o) => anyhow::bail!("STORAGE_DRIVER noto'g'ri: {o} (local | s3)"),
    };
    Ok(StorageConfig { dir: get("STORAGE_DIR").unwrap_or_else(|| "./data/storage".into()).into(), s3 })
}

#[derive(Clone)]
pub struct MailConfig {
    pub host: String,
    pub port: u16,
    pub secure: bool,
    pub user: String,
    pub password: String,
    /// SMTP xato kodini jurnalga yozish
    pub log_codes: bool,
}

impl std::fmt::Debug for MailConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MailConfig {{ host: {}, port: {}, .. }}", self.host, self.port)
    }
}

fn mail_config(get: impl Fn(&str) -> Option<String>) -> anyhow::Result<Option<MailConfig>> {
    let (user, password) = (get("BOT_GMAIL_ACCOUNT"), get("BOT_GMAIL_APP_PASSWORD"));
    let (user, password) = match (user, password) {
        (Some(u), Some(p)) => (u.trim().to_string(), p.split_whitespace().collect()),
        (None, None) => return Ok(None),
        _ => anyhow::bail!("BOT_GMAIL_ACCOUNT va BOT_GMAIL_APP_PASSWORD birga berilishi kerak"),
    };
    Ok(Some(MailConfig {
        host: get("SMTP_HOST").unwrap_or_else(|| "smtp.gmail.com".into()),
        port: match get("SMTP_PORT") {
            Some(v) => v.parse().map_err(|_| anyhow::anyhow!("SMTP_PORT noto'g'ri"))?,
            None => 465,
        },
        secure: !matches!(get("SMTP_SECURE").as_deref(), Some("0" | "false" | "no")),
        user,
        password,
        log_codes: matches!(get("NOTIFIER_DEBUG_LOG_CODES").as_deref(), Some("1" | "true" | "yes")),
    }))
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Contacts {
    pub address_uz: Option<String>,
    pub address_ru: Option<String>,
    pub address_en: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub telegram: Option<String>,
    pub instagram: Option<String>,
    pub map_url: Option<String>,
}

impl Contacts {
    pub fn address(&self, lang: crate::i18n::Lang) -> Option<&str> {
        let l = match lang {
            crate::i18n::Lang::Uz => &self.address_uz,
            crate::i18n::Lang::Ru => &self.address_ru,
            crate::i18n::Lang::En => &self.address_en,
        };
        l.as_deref().or(self.address_uz.as_deref())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatProviderKind {
    Faq,
    Anthropic,
}

#[derive(Clone, Debug)]
pub struct ChatConfig {
    pub provider: ChatProviderKind,
    pub anthropic_api_key: Option<String>,
    pub model: String,
    /// Bitta IP yoki bitta sessiyadan daqiqasiga nechta xabar
    pub rate_limit_per_minute: u32,
    /// Kuniga nechta LLM so'rovi; tugasa FaqProvider javob beradi
    pub daily_limit: i32,
}

impl ChatConfig {
    pub fn llm_enabled(&self) -> bool {
        self.provider == ChatProviderKind::Anthropic && self.anthropic_api_key.is_some()
    }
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
        let jwt_secret = get("JWT_SECRET").ok_or_else(|| anyhow::anyhow!("JWT_SECRET kerak"))?;
        let secrets_key = crate::secrets::master_key(&get("SECRETS_KEY").unwrap_or_else(|| jwt_secret.clone()));
        Ok(Self {
            secrets_key,
            storage: storage_config(get)?,
            mail: mail_config(get)?,
            audio: AudioConfig {
                tts_url: get("TTS_URL").unwrap_or_else(|| "http://127.0.0.1:8090".into()).trim_end_matches('/').to_string(),
                tts_token: get("TTS_TOKEN"),
                dir: get("AUDIO_DIR").unwrap_or_else(|| "./data/audio".into()).into(),
                max_chars: get("AUDIO_MAX_CHARS").and_then(|v| v.parse().ok()).unwrap_or(20_000).clamp(500, 30_000),
                daily_limit: get("AUDIO_DAILY_LIMIT").and_then(|v| v.parse().ok()).unwrap_or(30).max(0),
            },
            database_url: get("DATABASE_URL").ok_or_else(|| anyhow::anyhow!("DATABASE_URL kerak"))?,
            bind_addr: get("BIND_ADDR").unwrap_or_else(|| "0.0.0.0:8080".into()),
            jwt_secret,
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
            contacts: Contacts {
                address_uz: get("CENTER_ADDRESS"),
                address_ru: get("CENTER_ADDRESS_RU"),
                address_en: get("CENTER_ADDRESS_EN"),
                phone: get("CENTER_PHONE"),
                email: get("CENTER_EMAIL"),
                telegram: get("CENTER_TELEGRAM"),
                instagram: get("CENTER_INSTAGRAM"),
                map_url: get("CENTER_MAP_URL"),
            },
            chat: ChatConfig {
                provider: match get("CHAT_PROVIDER").as_deref().map(str::to_ascii_lowercase).as_deref() {
                    None | Some("faq") => ChatProviderKind::Faq,
                    Some("anthropic") => ChatProviderKind::Anthropic,
                    Some(o) => anyhow::bail!("CHAT_PROVIDER noto'g'ri: {o} (faq | anthropic)"),
                },
                anthropic_api_key: get("ANTHROPIC_API_KEY"),
                model: get("CHAT_MODEL").unwrap_or_else(|| "claude-opus-5-5".into()),
                rate_limit_per_minute: get("CHAT_RATE_LIMIT").and_then(|v| v.parse().ok()).unwrap_or(10).max(1),
                daily_limit: get("CHAT_DAILY_LIMIT").and_then(|v| v.parse().ok()).unwrap_or(500).max(0),
            },
            redis_url: get("REDIS_URL").unwrap_or_else(|| "redis://127.0.0.1:6379".into()),
            session_rate_limit: get("RATE_LIMIT_PER_MIN")
                .and_then(|v| v.parse().ok())
                .unwrap_or(crate::limits::SESSION_LIMIT)
                .max(1),
            trust_proxy: matches!(get("TRUST_PROXY").as_deref(), Some("1" | "true" | "yes")),
            telegram_enabled: matches!(get("TELEGRAM_ENABLED").as_deref(), Some("1" | "true" | "yes")),
        })
    }
}

#[cfg(test)]
impl Config {
    /// `#[sqlx::test]` uchun: tashqi xizmatlarsiz minimal sozlama
    pub fn for_test() -> Self {
        Self {
            database_url: String::new(),
            bind_addr: "127.0.0.1:0".into(),
            jwt_secret: "test-secret".into(),
            jwt_ttl_hours: 1,
            timezone: chrono_tz::Asia::Tashkent,
            center_name: "Test".into(),
            center_name_ru: "Test".into(),
            center_name_en: "Test".into(),
            notify_delay_minutes: 0,
            cors_origins: vec![],
            owner_login: "owner".into(),
            owner_password: "owner12345".into(),
            owner_name: "Owner".into(),
            contacts: Contacts::default(),
            chat: ChatConfig {
                provider: ChatProviderKind::Faq,
                anthropic_api_key: None,
                model: String::new(),
                rate_limit_per_minute: 100,
                daily_limit: 0,
            },
            session_rate_limit: crate::limits::SESSION_LIMIT,
            trust_proxy: false,
            telegram_enabled: false,
            redis_url: String::new(),
            secrets_key: crate::secrets::master_key("test-secret"),
            mail: None,
            storage: StorageConfig {
                dir: std::env::temp_dir().join(format!("tc-storage-{}", uuid::Uuid::new_v4())),
                s3: None,
            },
            audio: AudioConfig {
                tts_url: "http://127.0.0.1:1".into(),
                tts_token: None,
                dir: std::env::temp_dir().join("tc-test-audio"),
                max_chars: 2000,
                daily_limit: 5,
            },
        }
    }
}
