//! Ota-ona javoblarini qabul qilish. Akkauntga kelgan xabar FAQAT "javob kutilayotgan" davomat ishi bor
//! ota-onadan bo'lsa saqlanadi; boshqa hamma xabarlar o'qilmaydi, saqlanmaydi va logga yozilmaydi.
//! Tahlilni (AI) API bajaradi: u `agent_cases.parent_reply` ni o'qiydi.

use sqlx::PgPool;
use tokio::sync::mpsc::UnboundedReceiver;

/// Shaxsiy chatdan kelgan xabar
#[derive(Debug)]
pub struct Incoming {
    pub user_id: i64,
    pub text: String,
    /// Telegram'dagi yuborilgan vaqti (unix soniya)
    pub date: i64,
}

/// `true` — xabar biror ishga yozildi
pub async fn record(db: &PgPool, m: &Incoming) -> sqlx::Result<bool> {
    // Bir nechta ochiq ish bo'lsa — oxirgi yuborilganiga. Bir necha xabar bitta javobga qo'shiladi.
    // Ishdagi xabar yuborilishidan OLDIN yozilganlar javob hisoblanmaydi.
    let r = sqlx::query(
        "UPDATE agent_cases SET
             parent_reply = left(concat_ws(E'\\n', parent_reply, $2::text), 1500),
             replied_at = now(), updated_at = now()
         WHERE id = (
             SELECT c.id FROM agent_cases c
             JOIN parent_contacts pc ON pc.id = c.parent_contact_id
             JOIN notification_jobs j ON j.id = c.job_id
             WHERE pc.telegram_user_id = $1 AND c.status = 'awaiting_reply'
               AND j.status = 'sent' AND to_timestamp($3) >= date_trunc('second', j.sent_at) - interval '1 minute'
             ORDER BY c.sent_at DESC LIMIT 1
         )",
    )
    .bind(m.user_id)
    .bind(&m.text)
    .bind(m.date as f64)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn run(db: PgPool, mut rx: UnboundedReceiver<Incoming>) {
    while let Some(m) = rx.recv().await {
        match record(&db, &m).await {
            Ok(true) => tracing::info!("ota-ona javobi qabul qilindi"),
            Ok(false) => {}
            Err(e) => tracing::warn!(error = ?e, "javobni saqlashda xato"),
        }
    }
}
