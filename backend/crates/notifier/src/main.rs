//! Ota-ona nazorati xabarnomalari: o'quvchi darsga kelmasa, ota-onaning Telegram akkauntiga
//! **matn + ovozli xabar** yuboradi. TDLib orqali oddiy Telegram akkaunt nomidan ishlaydi.
//!
//! Buyruqlar:
//!   notifier login              — markaz Telegram akkauntiga bir marta kirish (telefon + kod)
//!   notifier run                — navbatni kuzatib xabar yuborish (asosiy rejim)
//!   notifier tts "matn" [uz|ru|en] — faqat TTS ni sinash: ./data/voice/test.ogg yaratadi
//!   notifier send-test @user    — bitta test xabar (matn + ovoz) yuborish
//!
//! `TELEGRAM_ENABLED` true bo'lmasa (default) Telegram bilan bog'liq buyruqlar darhol chiqib ketadi:
//! login so'ralmaydi, TDLib ishga tushmaydi. Yo'qlama xabarlarni navbatga yozaveradi.

mod account;
mod config;
mod inbox;
mod telegram;
mod tts;
mod worker;

use anyhow::Context;
use tracing_subscriber::EnvFilter;

use crate::{config::Config, telegram::Telegram, tts::Tts};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Buzuq qator topilsa dotenvy undan keyingilarini o'qimaydi — jim o'tib ketmasin (qatorning o'zida sir bo'lishi mumkin)
    if let Err(e) = dotenvy::dotenv()
        && !e.not_found()
    {
        eprintln!("DIQQAT: .env to'liq o'qilmadi: bo'shliqli qiymatlarni qo'shtirnoqqa oling");
    }
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "notifier=info".into()))
        .init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("run");

    if cmd == "tts" {
        // Telegram'siz TTS sinovi — DATABASE_URL/TG_* shart emas
        let tts_cfg = config_tts_only()?;
        let tts = Tts::new(tts_cfg, "./data/voice".into())?;
        let text = args.get(1).cloned().unwrap_or_else(|| {
            "Assalomu alaykum. Farzandingiz bugun darsga kelmadi. Hurmat bilan, IT Park o'quv markazi.".into()
        });
        let lang = args.get(2).map(String::as_str).unwrap_or("uz");
        let v = tts.synthesize(&text, lang, "test").await?;
        println!("Tayyor: {} ({} soniya)", v.path.display(), v.duration_secs);
        return Ok(());
    }

    if !telegram_enabled() {
        eprintln!(
            "Telegram xabarnomalari o'chiq (TELEGRAM_ENABLED=false). Xabarlar navbatda saqlanadi, yuborilmaydi. \
             Yoqish: backend/.env da TELEGRAM_ENABLED=true"
        );
        return Ok(());
    }

    let cfg = Config::from_env()?;
    let tg = Telegram::start(&cfg).await?;

    match cmd {
        "login" => {
            tg.authorize(true).await?;
            println!("Kirildi: {}. Endi `notifier run` ni ishga tushiring.", tg.me().await?);
        }
        "send-test" => {
            let target = args
                .get(1)
                .context("Foydalanish: notifier send-test @username | +998901234567")?;
            tg.authorize(false).await?;
            let (username, phone) = if target.starts_with('+') {
                (None, target.as_str())
            } else {
                (Some(target.trim_start_matches('@')), "")
            };
            let to = tg.resolve(None, username, phone, "Test").await?;
            let text = "Bu IT Park o'quv markazi xabarnoma tizimining test xabari.";
            tg.send_text(to.chat_id, text).await?;
            let tts = Tts::new(cfg.tts.clone(), cfg.voice_dir.clone())?;
            if tts.enabled() {
                let v = tts.synthesize(text, "uz", "send-test").await?;
                tg.send_voice(to.chat_id, &v.path, v.duration_secs).await?;
            }
            println!("Yuborildi ✓");
        }
        "run" => {
            // Akkaunt ulanmagan bo'lsa ham ishga tushadi: ulash paneldan (docs/telegram-account.md),
            // xabar yuborish akkaunt `Ready` bo'lgach boshlanadi
            let db = sqlx::postgres::PgPoolOptions::new()
                .max_connections(3)
                .connect(&cfg.database_url)
                .await?;
            account::clear_stale(&db).await.context("telegram_auth jadvali topilmadi — API migratsiyalarini bajaring")?;
            let tg = std::sync::Arc::new(tg);
            tokio::spawn(account::serve(db.clone(), tg.clone()));
            if let Some(rx) = tg.take_incoming() {
                tokio::spawn(inbox::run(db.clone(), rx));
            }
            let tts = Tts::new(cfg.tts.clone(), cfg.voice_dir.clone())?;
            worker::run(cfg, db, tg, tts).await?;
        }
        other => anyhow::bail!("Noma'lum buyruq: {other} (login | run | tts | send-test)"),
    }
    Ok(())
}

fn config_tts_only() -> anyhow::Result<config::TtsConfig> {
    // Config::from_env TG_* ni talab qiladi, shuning uchun vaqtinchalik qiymat beramiz
    for (k, v) in [
        ("DATABASE_URL", "postgres://unused"),
        ("TG_API_ID", "0"),
        ("TG_API_HASH", "unused"),
    ] {
        if std::env::var(k).map(|v| v.is_empty()).unwrap_or(true) {
            unsafe { std::env::set_var(k, v) };
        }
    }
    Ok(Config::from_env()?.tts)
}

fn telegram_enabled() -> bool {
    matches!(
        std::env::var("TELEGRAM_ENABLED").ok().as_deref(),
        Some("1" | "true" | "yes")
    )
}
