//! Navbatdagi xabarlarni (`notification_jobs`) olib, Telegram'ga yuboradi.
//!
//! Bir nechta notifier nusxasi ishlasa ham xavfsiz: `FOR UPDATE SKIP LOCKED`.

use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use uuid::Uuid;

use crate::{config::Config, telegram::Telegram, tts::Tts};

#[derive(Debug, sqlx::FromRow)]
struct Job {
    id: Uuid,
    attempts: i32,
    send_text: bool,
    send_voice: bool,
    text: String,
    language: String,
    parent_id: Uuid,
    parent_name: String,
    phone: String,
    telegram_username: Option<String>,
    telegram_user_id: Option<i64>,
}

/// Shundan eski kutib qolgan xabarlar yuborilmaydi (send_after bo'yicha). `claim` dagi interval bilan bir xil.
const EXPIRE_AFTER_HOURS: i32 = 24;

pub async fn run(cfg: Config, db: PgPool, tg: Arc<Telegram>, tts: Tts) -> anyhow::Result<()> {
    // Avvalgi ishga tushirishda "processing"da qolib ketganlarni qaytaramiz
    sqlx::query("UPDATE notification_jobs SET status='pending' WHERE status='processing'")
        .execute(&db)
        .await?;
    // Notifier o'chiq turgan paytda to'plangan eski xabarlar ota-onaga kechikib bormasin
    let expired = sqlx::query(
        "UPDATE notification_jobs SET status='expired', last_error=$1
         WHERE status='pending' AND send_after < now() - make_interval(hours => $2)",
    )
    .bind(format!("{EXPIRE_AFTER_HOURS} soatdan eski — yuborilmadi"))
    .bind(EXPIRE_AFTER_HOURS)
    .execute(&db)
    .await?
    .rows_affected();
    if expired > 0 {
        tracing::warn!(expired, "{EXPIRE_AFTER_HOURS} soatdan eski xabarlar yuborilmaydi ('expired')");
    }
    tts.cleanup_old().await;
    tracing::info!(tts = tts.enabled(), "worker ishga tushdi, navbat kuzatilmoqda");

    loop {
        // Akkaunt ulanmagan (yoki uzilgan) bo'lsa navbatga tegmaymiz: xabarlar 'pending' holatida kutadi
        if !tg.is_ready() {
            tokio::time::sleep(Duration::from_secs(cfg.poll_interval_secs)).await;
            continue;
        }
        match claim(&db).await {
            Ok(Some(job)) => {
                let id = job.id;
                let attempts = job.attempts;
                match process(&tg, &tts, &db, job).await {
                    Ok(()) => {
                        sqlx::query(
                            "UPDATE notification_jobs SET status='sent', sent_at=now(), last_error=NULL WHERE id=$1",
                        )
                        .bind(id)
                        .execute(&db)
                        .await?;
                        tracing::info!(%id, "yuborildi");
                    }
                    Err(e) => {
                        let msg = format!("{e:#}");
                        let failed = attempts >= cfg.max_attempts;
                        // Eksponensial kutish: 1, 2, 4, 8 ... daqiqa
                        let backoff = 60i64 * 2i64.pow((attempts - 1).clamp(0, 6) as u32);
                        sqlx::query(
                            "UPDATE notification_jobs SET status = $2, last_error = $3,
                                    send_after = now() + make_interval(secs => $4) WHERE id = $1",
                        )
                        .bind(id)
                        .bind(if failed { "failed" } else { "pending" })
                        .bind(&msg)
                        .bind(backoff as f64)
                        .execute(&db)
                        .await?;
                        tracing::warn!(%id, attempts, failed, error = %msg, "yuborilmadi");
                    }
                }
                tokio::time::sleep(Duration::from_secs(cfg.send_interval_secs)).await;
            }
            Ok(None) => tokio::time::sleep(Duration::from_secs(cfg.poll_interval_secs)).await,
            Err(e) => {
                tracing::error!(error = ?e, "navbatni o'qishda xato");
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    }
}

async fn claim(db: &PgPool) -> sqlx::Result<Option<Job>> {
    sqlx::query_as(
        "WITH next AS (
            SELECT id FROM notification_jobs
            WHERE status = 'pending' AND send_after <= now()
              AND send_after > now() - interval '24 hours' 
            ORDER BY send_after FOR UPDATE SKIP LOCKED LIMIT 1
         ), upd AS (
            UPDATE notification_jobs n SET status = 'processing', attempts = n.attempts + 1
            FROM next WHERE n.id = next.id
            RETURNING n.id, n.attempts, n.send_text, n.send_voice, n.text, n.language, n.parent_contact_id
         )
         SELECT upd.id, upd.attempts, upd.send_text, upd.send_voice, upd.text, upd.language,
                pc.id AS parent_id, pc.full_name AS parent_name, pc.phone, pc.telegram_username, pc.telegram_user_id
         FROM upd JOIN parent_contacts pc ON pc.id = upd.parent_contact_id",
    )
    .fetch_optional(db)
    .await
}

async fn process(tg: &Telegram, tts: &Tts, db: &PgPool, job: Job) -> anyhow::Result<()> {
    let to = tg
        .resolve(
            job.telegram_user_id,
            job.telegram_username.as_deref(),
            &job.phone,
            &job.parent_name,
        )
        .await?;
    if job.telegram_user_id != Some(to.user_id) {
        sqlx::query("UPDATE parent_contacts SET telegram_user_id = $2 WHERE id = $1")
            .bind(job.parent_id)
            .bind(to.user_id)
            .execute(db)
            .await?;
    }
    // Ovoz AVVAL tayyorlanadi: TTS yiqilsa hali hech narsa yuborilmagan bo'ladi va qayta urinishda
    // ota-onaga bir xil matn ikki marta bormaydi.
    let voice = if job.send_voice && tts.enabled() {
        Some(tts.synthesize(&job.text, &job.language, &job.id.to_string()).await?)
    } else {
        None
    };
    if job.send_text {
        tg.send_text(to.chat_id, &job.text).await?;
    }
    if let Some(voice) = voice {
        tg.send_voice(to.chat_id, &voice.path, voice.duration_secs).await?;
    }
    Ok(())
}
