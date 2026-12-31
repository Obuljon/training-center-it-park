//! To'lov jadvallari bilan ishlash. Qoida va ruxsat tekshiruvi yo'q — ular `service` da.

use chrono::{NaiveDate};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::i18n::Lang;

use super::{FeeRow, PERIOD_DAYS, Payment, PeriodRow};

/// Davri boshlangan, lekin hali yozilmagan hisoblarni yozadi (takror yozilmaydi). Yozilganlar soni qaytadi.
/// `student` berilsa — faqat shu o'quvchi uchun.
pub async fn accrue(db: &PgPool, today: NaiveDate, student: Option<Uuid>) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "INSERT INTO charges (enrollment_id, student_id, period_no, period_start, amount)
         SELECT e.id, e.student_id, n, e.billing_start + n * $3, e.monthly_fee
         FROM enrollments e, generate_series(0, 240) AS n
         WHERE e.status = 'active' AND e.monthly_fee > 0 AND e.billing_start IS NOT NULL
           AND e.billing_start + n * $3 <= $1
           AND ($2::uuid IS NULL OR e.student_id = $2)
         ON CONFLICT (enrollment_id, period_no) DO NOTHING",
    )
    .bind(today)
    .bind(student)
    .bind(PERIOD_DAYS as i32)
    .execute(db)
    .await?;
    Ok(r.rows_affected())
}

pub(super) async fn periods_of(db: &PgPool, student: Uuid) -> sqlx::Result<Vec<PeriodRow>> {
    sqlx::query_as(
        "SELECT c.enrollment_id, e.group_id, g.name AS group_name, c.period_no, c.period_start, c.amount
         FROM charges c JOIN enrollments e ON e.id = c.enrollment_id JOIN groups g ON g.id = e.group_id
         WHERE c.student_id = $1
         ORDER BY c.period_start, g.name, c.period_no",
    )
    .bind(student)
    .fetch_all(db)
    .await
}

pub(super) async fn paid_total(db: &PgPool, student: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COALESCE(sum(amount), 0)::bigint FROM payments WHERE student_id = $1 AND voided_at IS NULL")
        .bind(student)
        .fetch_one(db)
        .await
}

pub(super) async fn fees_of(db: &PgPool, student: Uuid) -> sqlx::Result<Vec<FeeRow>> {
    sqlx::query_as(
        "SELECT e.group_id, g.name AS group_name, c.name AS course_name, e.status, e.monthly_fee, e.billing_start
         FROM enrollments e JOIN groups g ON g.id = e.group_id JOIN courses c ON c.id = g.course_id
         WHERE e.student_id = $1 AND e.status IN ('active', 'frozen')
         ORDER BY g.name",
    )
    .bind(student)
    .fetch_all(db)
    .await
}

pub(super) async fn payments_of(db: &PgPool, student: Uuid) -> sqlx::Result<Vec<Payment>> {
    sqlx::query_as(
        "SELECT p.id, p.amount, p.paid_at, p.method, p.note, b.full_name AS created_by_name, p.created_at,
                p.voided_at, p.void_reason
         FROM payments p JOIN persons b ON b.id = p.created_by
         WHERE p.student_id = $1 ORDER BY p.paid_at DESC, p.created_at DESC",
    )
    .bind(student)
    .fetch_all(db)
    .await
}

pub(super) async fn is_student(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT role = 'student' FROM persons WHERE id = $1").bind(id).fetch_one(db).await
}

/// (id, holat, to'lov boshlangan sana) — qator tranzaksiya oxirigacha band qilinadi
pub(super) async fn lock_enrollment(
    db: impl PgExecutor<'_>,
    group: Uuid,
    student: Uuid,
) -> sqlx::Result<Option<(Uuid, String, Option<NaiveDate>)>> {
    sqlx::query_as("SELECT id, status, billing_start FROM enrollments WHERE group_id = $1 AND student_id = $2 FOR UPDATE")
        .bind(group)
        .bind(student)
        .fetch_optional(db)
        .await
}

pub(super) async fn update_fee(
    db: impl PgExecutor<'_>,
    enrollment: Uuid,
    fee: Option<i64>,
    billing_start: Option<NaiveDate>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE enrollments SET monthly_fee = $2, billing_start = $3 WHERE id = $1")
        .bind(enrollment)
        .bind(fee)
        .bind(billing_start)
        .execute(db)
        .await?;
    Ok(())
}

pub(super) struct NewPayment<'a> {
    pub student: Uuid,
    pub amount: i64,
    pub paid_at: NaiveDate,
    pub method: &'a str,
    pub note: Option<&'a str>,
    pub created_by: Uuid,
}

pub(super) async fn insert_payment(db: &PgPool, p: NewPayment<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO payments (student_id, amount, paid_at, method, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(p.student)
    .bind(p.amount)
    .bind(p.paid_at)
    .bind(p.method)
    .bind(p.note)
    .bind(p.created_by)
    .fetch_one(db)
    .await
}

pub(super) async fn payment_student(db: &PgPool, payment: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT student_id FROM payments WHERE id = $1").bind(payment).fetch_optional(db).await
}

/// `false` — to'lov allaqachon bekor qilingan
pub(super) async fn void_payment(db: &PgPool, payment: Uuid, by: Uuid, reason: &str) -> sqlx::Result<bool> {
    let r = sqlx::query("UPDATE payments SET voided_at = now(), voided_by = $2, void_reason = $3 WHERE id = $1 AND voided_at IS NULL")
        .bind(payment)
        .bind(by)
        .bind(reason)
        .execute(db)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub(super) async fn cancel_pending_reminders(db: &PgPool, student: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE notification_jobs SET status = 'cancelled' WHERE kind = 'payment_due' AND student_id = $1 AND status = 'pending'")
        .bind(student)
        .execute(db)
        .await?;
    Ok(())
}

/// Hisoblangan davr + o'quvchi ma'lumoti (qarzdorlar ro'yxati uchun)
#[derive(Debug, sqlx::FromRow)]
pub(super) struct DebtRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub paid: i64,
    #[sqlx(flatten)]
    pub period: PeriodRow,
}

/// Doiradagi hamma hisoblar, o'quvchi bo'yicha guruhlangan tartibda
pub(super) async fn debt_rows(db: &PgPool, scope: Option<Uuid>) -> sqlx::Result<Vec<DebtRow>> {
    sqlx::query_as(
        "SELECT p.id AS student_id, p.full_name, p.phone,
                COALESCE((SELECT sum(y.amount) FROM payments y WHERE y.student_id = p.id AND y.voided_at IS NULL), 0)::bigint AS paid,
                c.enrollment_id, e.group_id, g.name AS group_name, c.period_no, c.period_start, c.amount
         FROM persons p
         JOIN charges c ON c.student_id = p.id
         JOIN enrollments e ON e.id = c.enrollment_id
         JOIN groups g ON g.id = e.group_id
         WHERE p.role = 'student' AND p.deleted_at IS NULL AND ($1::uuid IS NULL OR p.tenant_id = $1)
         ORDER BY p.id, c.period_start, g.name, c.period_no",
    )
    .bind(scope)
    .fetch_all(db)
    .await
}

#[derive(Debug, sqlx::FromRow)]
pub(super) struct ParentRow {
    pub id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub notify_text: bool,
    pub notify_voice: bool,
    pub language: Lang,
    /// Yaqinda eslatma olgan
    pub recent: bool,
}

/// Xabar oladigan faol ota-onalar
pub(super) async fn parents_of(db: &PgPool, students: &[Uuid], cooldown_days: i32) -> sqlx::Result<Vec<ParentRow>> {
    sqlx::query_as(
        "SELECT pc.id, pc.student_id, pc.full_name, pc.notify_text, pc.notify_voice, pc.language,
                EXISTS (SELECT 1 FROM notification_jobs j
                        WHERE j.parent_contact_id = pc.id AND j.kind = 'payment_due'
                          AND j.status IN ('pending', 'processing', 'sent')
                          AND j.created_at > now() - make_interval(days => $2)) AS recent
         FROM parent_contacts pc
         WHERE pc.student_id = ANY($1) AND pc.is_active AND (pc.notify_text OR pc.notify_voice)
         ORDER BY pc.created_at",
    )
    .bind(students)
    .bind(cooldown_days)
    .fetch_all(db)
    .await
}

pub(super) async fn queue_reminder(db: impl PgExecutor<'_>, parent: &ParentRow, text: &str) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO notification_jobs (kind, student_id, parent_contact_id, send_text, send_voice, text, send_after, language)
         VALUES ('payment_due', $1, $2, $3, $4, $5, now(), $6)",
    )
    .bind(parent.student_id)
    .bind(parent.id)
    .bind(parent.notify_text)
    .bind(parent.notify_voice)
    .bind(text)
    .bind(parent.language)
    .execute(db)
    .await?;
    Ok(())
}
