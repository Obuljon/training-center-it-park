//! Fon vazifalari (har 10 daqiqada):
//! - vaqti o'tgan, lekin yo'qlama qilinmagan darslarni `completed` qiladi
//! - barcha darslari o'tgan guruhlarni `finished`, o'quvchilarini `finished` qiladi
//! - 30 kundan eski chatbot suhbatlari va sarf statistikasini o'chiradi
//! - eski audio xatolari va hech kimga kerak bo'lmay qolgan audio fayllarni tozalaydi

use std::time::Duration;

use crate::state::AppState;

pub fn spawn(st: AppState) {
    // Telegram'dan kelgan ota-ona javoblari tez tahlil qilinsin
    let replies = st.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        loop {
            tick.tick().await;
            if let Err(e) = crate::modules::deletion::run_due(&replies).await {
                tracing::warn!(error = ?e, "admin arxivlash xatosi");
            }
            if let Err(e) = crate::modules::cases::analyse_pending(&replies).await {
                tracing::warn!(error = ?e, "javob tahlili xatosi");
            }
        }
    });
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(600));
        loop {
            tick.tick().await;
            if let Err(e) = run_once(&st).await {
                tracing::warn!(error = ?e, "fon vazifasi xatosi");
            }
        }
    });
}

async fn run_once(st: &AppState) -> anyhow::Result<()> {
    let today = st.today();
    let now = st.now_time();
    let done = sqlx::query(
        "UPDATE lessons SET status = 'completed'
         WHERE status = 'scheduled' AND (date < $1 OR (date = $1 AND end_time < $2))",
    )
    .bind(today)
    .bind(now)
    .execute(&st.db)
    .await?
    .rows_affected();

    let finished: Vec<uuid::Uuid> = sqlx::query_scalar(
        "UPDATE groups g SET status = 'finished'
         WHERE g.status = 'active'
           AND NOT EXISTS (SELECT 1 FROM lessons l WHERE l.group_id = g.id AND l.status = 'scheduled')
           AND EXISTS (SELECT 1 FROM lessons l WHERE l.group_id = g.id)
         RETURNING g.id",
    )
    .fetch_all(&st.db)
    .await?;
    if !finished.is_empty() {
        sqlx::query("UPDATE enrollments SET status = 'finished' WHERE group_id = ANY($1) AND status = 'active'")
            .bind(&finished)
            .execute(&st.db)
            .await?;
    }
    // Davri boshlangan o'quvchilarga oylik hisob yoziladi (takror yozilmaydi)
    let accrued = crate::modules::payments::accrue(&st.db, today, None).await?;
    if accrued > 0 {
        tracing::info!(charges_created = accrued, "to'lov hisoblari yozildi");
    }
    // Davomat nazoratchisi: ish vaqtida yangi case'lar (har juftlik uchun bir marta, takror ochilmaydi)
    if (8..=20).contains(&chrono::Timelike::hour(&now)) {
        crate::modules::cases::scan(st, None).await?;
    }
    sqlx::query("DELETE FROM captchas WHERE expires_at < now() - interval '1 hour'")
        .execute(&st.db)
        .await?;
    crate::modules::visits::cleanup(st).await?;
    crate::modules::sessions::cleanup(&st.db).await?;
    let chats = sqlx::query("DELETE FROM chat_sessions WHERE last_at < now() - interval '30 days'")
        .execute(&st.db)
        .await?
        .rows_affected();
    sqlx::query("DELETE FROM chat_usage WHERE day < $1::date - 30")
        .bind(today)
        .execute(&st.db)
        .await?;
    if let Err(e) = crate::modules::lesson_audio::cleanup(st).await {
        tracing::warn!(error = ?e, "audio tozalash xatosi");
    }
    if chats > 0 {
        tracing::info!(chat_sessions_deleted = chats, "eski suhbatlar tozalandi");
    }
    if done > 0 || !finished.is_empty() {
        tracing::info!(
            lessons_completed = done,
            groups_finished = finished.len(),
            "fon vazifasi"
        );
    }
    Ok(())
}
