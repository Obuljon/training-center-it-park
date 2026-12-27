//! `agent_cases` bilan ishlash. Qoida va ruxsat tekshiruvi yo'q.

use chrono::NaiveDate;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::i18n::Lang;

use super::{Analysis, CaseRow};

const SELECT: &str = "SELECT c.id, c.status, c.student_id, s.full_name AS student_name, g.name AS group_name, co.name AS course_name,
        pc.full_name AS parent_name, pc.phone AS parent_phone, c.absent_count, c.language, c.draft_text, c.ai_written,
        c.sent_at, c.parent_reply, c.replied_at, c.reason, c.reason_kind, c.return_date, c.severity, c.suggested_reply,
        c.closed_note, j.status AS delivery, c.created_at
     FROM agent_cases c
     LEFT JOIN notification_jobs j ON j.id = c.job_id
     JOIN persons s ON s.id = c.student_id
     JOIN groups g ON g.id = c.group_id
     JOIN courses co ON co.id = g.course_id
     JOIN parent_contacts pc ON pc.id = c.parent_contact_id";

#[derive(sqlx::FromRow)]
pub(super) struct Candidate {
    pub student_id: Uuid,
    pub group_id: Uuid,
    pub tenant_id: Option<Uuid>,
    pub student_name: String,
    pub course_name: String,
    pub parent_contact_id: Uuid,
    pub parent_name: String,
    pub language: String,
    pub streak: i64,
}

/// Faol guruhda oxirgi `STREAK_MIN`+ dars ketma-ket sababsiz qoldirilgan o'quvchilar (ochiq/yaqinda yopilgan case'siz)
const CANDIDATES_SQL: &str = "
WITH ranked AS (
    SELECT a.student_id, l.group_id, a.status,
           row_number() OVER (PARTITION BY a.student_id, l.group_id ORDER BY l.date DESC, l.lesson_no DESC) AS rn
    FROM attendance a JOIN lessons l ON l.id = a.lesson_id
    WHERE l.status = 'completed' AND l.date >= $1
), streaks AS (
    SELECT student_id, group_id,
           COALESCE(MIN(rn) FILTER (WHERE status <> 'absent') - 1, COUNT(*)) AS streak
    FROM ranked GROUP BY student_id, group_id
)
SELECT st.student_id, st.group_id, p.tenant_id, p.full_name AS student_name, co.name AS course_name,
       pc.id AS parent_contact_id, pc.full_name AS parent_name, pc.language, st.streak
FROM streaks st
JOIN persons p ON p.id = st.student_id AND p.deleted_at IS NULL
JOIN enrollments e ON e.student_id = st.student_id AND e.group_id = st.group_id AND e.status = 'active'
JOIN groups g ON g.id = st.group_id AND g.status = 'active'
JOIN courses co ON co.id = g.course_id
JOIN LATERAL (
    SELECT id, full_name, language FROM parent_contacts
    WHERE student_id = st.student_id AND is_active AND notify_text
    ORDER BY created_at LIMIT 1
) pc ON TRUE
WHERE st.streak >= $2
  AND ($3::uuid IS NULL OR p.tenant_id = $3)
  AND NOT EXISTS (
      SELECT 1 FROM agent_cases c
      WHERE c.student_id = st.student_id AND c.group_id = st.group_id
        AND (c.status NOT IN ('closed','rejected') OR c.updated_at > now() - make_interval(days => $4::int))
  )
ORDER BY st.streak DESC, p.full_name
LIMIT $5";

/// Chegaralar: necha ketma-ket dars, qaysi sanadan, yopilgandan keyingi tanaffus, bir martalik limit
pub(super) struct CandidateFilter {
    pub since: NaiveDate,
    pub streak_min: i64,
    pub tenant: Option<Uuid>,
    pub cooldown_days: i32,
    pub limit: i64,
}

pub(super) async fn candidates(db: &PgPool, f: CandidateFilter) -> sqlx::Result<Vec<Candidate>> {
    sqlx::query_as(CANDIDATES_SQL)
        .bind(f.since)
        .bind(f.streak_min)
        .bind(f.tenant)
        .bind(f.cooldown_days)
        .bind(f.limit)
        .fetch_all(db)
        .await
}

/// Ochilgan bo'lsa `true`. Parallel skaner bir vaqtda ochsa, noyob indeks ikkinchisini to'xtatadi.
pub(super) async fn insert(db: &PgPool, c: &Candidate, lang: Lang, text: &str, ai_written: bool) -> sqlx::Result<bool> {
    let res = sqlx::query(
        "INSERT INTO agent_cases (tenant_id, student_id, group_id, parent_contact_id, absent_count, language, draft_text, ai_written)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING",
    )
    .bind(c.tenant_id)
    .bind(c.student_id)
    .bind(c.group_id)
    .bind(c.parent_contact_id)
    .bind(c.streak as i32)
    .bind(lang.code())
    .bind(text)
    .bind(ai_written)
    .execute(db)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub(super) async fn list(db: &PgPool, status: Option<String>, scope: Option<Uuid>) -> sqlx::Result<Vec<CaseRow>> {
    let sql = format!(
        "{SELECT} WHERE ($1::text IS NULL OR c.status = $1) AND ($2::uuid IS NULL OR c.tenant_id = $2)
         ORDER BY CASE c.status WHEN 'reply_review' THEN 0 WHEN 'pending_approval' THEN 1 WHEN 'awaiting_reply' THEN 2 ELSE 3 END,
                  c.updated_at DESC LIMIT 200"
    );
    sqlx::query_as(&sql).bind(status).bind(scope).fetch_all(db).await
}

pub(super) async fn get(db: &PgPool, scope: Option<Uuid>, id: Uuid) -> sqlx::Result<Option<CaseRow>> {
    sqlx::query_as(&format!("{SELECT} WHERE c.id = $1 AND ($2::uuid IS NULL OR c.tenant_id = $2)"))
        .bind(id)
        .bind(scope)
        .fetch_optional(db)
        .await
}

/// Case konteksti — xabar yuborish va tahlil uchun
#[derive(sqlx::FromRow)]
pub(super) struct CaseCtx {
    pub status: String,
    pub student_id: Uuid,
    pub parent_contact_id: Uuid,
    pub student_name: String,
    pub course_name: String,
    pub parent_name: String,
    pub notify_text: bool,
    pub notify_voice: bool,
    language: String,
}

impl CaseCtx {
    pub(super) fn lang(&self) -> Lang {
        Lang::parse(&self.language).unwrap_or_default()
    }
}

/// `scope` berilsa — faqat shu markaz case'i
pub(super) async fn find(db: &PgPool, scope: Option<Uuid>, id: Uuid) -> sqlx::Result<Option<CaseCtx>> {
    sqlx::query_as(
        "SELECT c.status, c.student_id, c.parent_contact_id, s.full_name AS student_name, co.name AS course_name,
                pc.full_name AS parent_name, pc.notify_text, pc.notify_voice, c.language
         FROM agent_cases c
         JOIN persons s ON s.id = c.student_id
         JOIN groups g ON g.id = c.group_id
         JOIN courses co ON co.id = g.course_id
         JOIN parent_contacts pc ON pc.id = c.parent_contact_id
         WHERE c.id = $1 AND ($2::uuid IS NULL OR c.tenant_id = $2)",
    )
    .bind(id)
    .bind(scope)
    .fetch_optional(db)
    .await
}

pub(super) async fn draft_text(db: &PgPool, id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT draft_text FROM agent_cases WHERE id = $1").bind(id).fetch_one(db).await
}

pub(super) async fn set_draft(db: &PgPool, id: Uuid, text: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE agent_cases SET draft_text = $2, ai_written = FALSE, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(text)
        .execute(db)
        .await?;
    Ok(())
}

/// `pending_approval` → `awaiting_reply`. `false` — case allaqachon boshqa holatda (ikki marta bosilgan).
pub(super) async fn mark_sent(db: impl PgExecutor<'_>, id: Uuid, text: &str) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE agent_cases SET status = 'awaiting_reply', draft_text = $2, sent_at = now(), updated_at = now()
         WHERE id = $1 AND status = 'pending_approval'",
    )
    .bind(id)
    .bind(text)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

pub(super) async fn set_job(db: impl PgExecutor<'_>, id: Uuid, job: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE agent_cases SET job_id = $2 WHERE id = $1").bind(id).bind(job).execute(db).await?;
    Ok(())
}

/// Matnni ota-onaga yuborish navbatiga qo'yadi (notifier Telegram yoqilganda oladi)
pub(super) async fn queue_message(db: impl PgExecutor<'_>, c: &CaseCtx, text: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO notification_jobs (kind, student_id, parent_contact_id, send_text, send_voice, text, send_after, language)
         VALUES ('agent_case', $1, $2, $3, $4, $5, now(), $6) RETURNING id",
    )
    .bind(c.student_id)
    .bind(c.parent_contact_id)
    .bind(c.notify_text)
    .bind(c.notify_voice)
    .bind(text)
    .bind(c.lang().code())
    .fetch_one(db)
    .await
}

/// Yuborilmaydigan yoki tugagan case: `rejected` yoki `closed`
pub(super) async fn finish(db: &PgPool, id: Uuid, status: &str, note: Option<String>) -> sqlx::Result<()> {
    sqlx::query("UPDATE agent_cases SET status = $2, closed_note = $3, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(status)
        .bind(note)
        .execute(db)
        .await?;
    Ok(())
}

/// `awaiting_reply` → `reply_review`. `false` — case allaqachon boshqa holatda.
pub(super) async fn save_reply(db: &PgPool, id: Uuid, text: &str, a: &Analysis, suggested: &str) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE agent_cases SET status = 'reply_review', parent_reply = $2, replied_at = COALESCE(replied_at, now()),
                reason = $3, reason_kind = $4, return_date = $5, severity = $6, suggested_reply = $7, updated_at = now()
         WHERE id = $1 AND status = 'awaiting_reply'",
    )
    .bind(id)
    .bind(text)
    .bind(&a.reason)
    .bind(a.reason_kind)
    .bind(a.return_date)
    .bind(a.severity)
    .bind(suggested)
    .execute(db)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// `reply_review` → `closed` (yuboriladigan javob bilan). `false` — case allaqachon boshqa holatda.
pub(super) async fn close_answered(db: impl PgExecutor<'_>, id: Uuid, reply: &str) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE agent_cases SET status = 'closed', suggested_reply = $2, updated_at = now() WHERE id = $1 AND status = 'reply_review'")
        .bind(id)
        .bind(reply)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

/// Javobi kelgan va `quiet_secs` davomida yangi xabar bo'lmagan case'lar
pub(super) async fn quiet_replies(db: &PgPool, quiet_secs: f64) -> sqlx::Result<Vec<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT id, parent_reply FROM agent_cases
         WHERE status = 'awaiting_reply' AND parent_reply IS NOT NULL AND replied_at < now() - make_interval(secs => $1)
         LIMIT 10",
    )
    .bind(quiet_secs)
    .fetch_all(db)
    .await
}
