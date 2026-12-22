use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    /// my.telegram.org → API development tools
    pub api_id: i32,
    pub api_hash: String,
    /// TDLib sessiyasi saqlanadigan papka (login bir marta qilinadi)
    pub tdlib_dir: PathBuf,
    /// Ovozli fayllar vaqtincha saqlanadigan papka
    pub voice_dir: PathBuf,
    pub tts: TtsConfig,
    /// Xabarlar orasidagi pauza (spam-filtrga tushmaslik uchun)
    pub send_interval_secs: u64,
    pub max_attempts: i32,
    pub poll_interval_secs: u64,
}

#[derive(Clone, Debug)]
pub enum TtsConfig {
    /// Azure Speech neural ovozlari — har til uchun alohida
    /// (default: uz-UZ-MadinaNeural, ru-RU-SvetlanaNeural, en-US-JennyNeural)
    Azure {
        key: String,
        region: String,
        voice_uz: String,
        voice_ru: String,
        voice_en: String,
    },
    /// Istalgan lokal TTS dasturi: matnni stdin'dan oladi, `{out}` ga WAV yozadi, `{lang}` — uz | ru | en.
    /// Masalan: `python3 scripts/mms_tts.py {out}` (facebook/mms-tts-uzb-script_latin)
    Command { cmd: String },
    /// Loyihadagi lokal ovoz servisi (`tts/`, edge-tts — bepul): `POST {url}/say` mp3 qaytaradi
    Service { url: String, token: Option<String> },
    /// Ovozli xabar yuborilmaydi, faqat matn
    None,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let req = |k: &str| get(k).ok_or_else(|| anyhow::anyhow!("{k} .env da berilmagan"));
        let tts = match get("TTS_PROVIDER").as_deref().unwrap_or("none") {
            "azure" => TtsConfig::Azure {
                key: req("AZURE_SPEECH_KEY")?,
                region: req("AZURE_SPEECH_REGION")?,
                voice_uz: get("AZURE_VOICE_UZ")
                    .or_else(|| get("AZURE_VOICE"))
                    .unwrap_or_else(|| "uz-UZ-MadinaNeural".into()),
                voice_ru: get("AZURE_VOICE_RU").unwrap_or_else(|| "ru-RU-SvetlanaNeural".into()),
                voice_en: get("AZURE_VOICE_EN").unwrap_or_else(|| "en-US-JennyNeural".into()),
            },
            "command" => TtsConfig::Command {
                cmd: req("TTS_COMMAND")?,
            },
            "service" => TtsConfig::Service {
                url: get("TTS_URL").unwrap_or_else(|| "http://127.0.0.1:8090".into()),
                token: get("TTS_TOKEN"),
            },
            "none" => TtsConfig::None,
            other => anyhow::bail!("TTS_PROVIDER noma'lum: {other} (service | azure | command | none)"),
        };
        Ok(Self {
            database_url: req("DATABASE_URL")?,
            api_id: req("TG_API_ID")?.parse()?,
            api_hash: req("TG_API_HASH")?,
            tdlib_dir: get("TDLIB_DIR").unwrap_or_else(|| "./data/tdlib".into()).into(),
            voice_dir: get("VOICE_DIR").unwrap_or_else(|| "./data/voice".into()).into(),
            tts,
            send_interval_secs: get("SEND_INTERVAL_SECS").and_then(|v| v.parse().ok()).unwrap_or(3),
            max_attempts: get("MAX_ATTEMPTS").and_then(|v| v.parse().ok()).unwrap_or(5),
            poll_interval_secs: get("POLL_INTERVAL_SECS").and_then(|v| v.parse().ok()).unwrap_or(5),
        })
    }
}
