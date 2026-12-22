//! O'quvchi to'lovlari (owner, admin, menejer).
//!
//! - Oylik summa har o'quvchi × guruh uchun alohida (`enrollments.monthly_fee`).
//! - To'lov davri: `billing_start` dan boshlab har 30 kun. Davr boshlanganda summa `charges` ga yoziladi va qotadi.
//! - To'lovlar eng eski to'lanmagan davrdan boshlab yopiladi (barcha guruhlar bo'yicha), ortig'i keyingi davrga o'tadi.
//! - Qoldiq saqlanmaydi: hisoblar va bekor qilinmagan to'lovlardan har safar hisoblanadi.
//! - To'lov yozuvi o'zgartirilmaydi: xato bo'lsa sabab bilan bekor qilinadi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, STAFF},
    domain::messages::{PaymentMessage, payment_text},
    error::{AppError, AppResult},
    i18n::Lang,
    modules::audit,
    state::AppState,
};

/// Davr uzunligi (kun)
pub const PERIOD_DAYS: i64 = 30;
/// Davr boshlanganidan shuncha kun o'tgach to'lanmagan summa "qarz" hisoblanadi
pub const GRACE_DAYS: i64 = 3;
const MAX_AMOUNT: i64 = 1_000_000_000;
const METHODS: [&str; 3] = ["cash", "card", "transfer"];

// ───────────────────────── Hisob-kitob (sof funksiyalar) ─────────────────────────

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct PeriodRow {
    pub enrollment_id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub period_no: i32,
    pub period_start: NaiveDate,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Period {
    #[serde(flatten)]
    pub row: PeriodRow,
    pub paid: i64,
    pub due: i64,
    /// Muddati o'tgan (davr boshidan GRACE_DAYS o'tgan) va to'lanmagan
    pub overdue: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Balance {
    pub charged: i64,
    pub paid: i64,
    /// Hozirgacha hisoblangan, lekin to'lanmagan jami summa
    pub debt: i64,
    /// Shundan muddati o'tganlari
    pub overdue: i64,
    /// Hisoblangandan ortiq to'langan summa (keyingi davrlarga o'tadi)
    pub advance: i64,
    /// Eng eski muddati o'tgan davr boshlanganiga necha kun bo'lgan
    pub days_overdue: i64,
}

/// To'lovlarni eng eski davrdan boshlab taqsimlaydi. `rows` davr boshlanishi bo'yicha tartiblangan bo'lishi shart.
pub fn allocate(rows: Vec<PeriodRow>, paid_total: i64, today: NaiveDate) -> (Vec<Period>, Balance) {
    let mut left = paid_total.max(0);
    let mut periods = Vec::with_capacity(rows.len());
    let (mut charged, mut debt, mut overdue, mut oldest) = (0i64, 0i64, 0i64, None::<NaiveDate>);
    for row in rows {
        let paid = left.min(row.amount);
        left -= paid;
        let due = row.amount - paid;
        let is_overdue = due > 0 && row.period_start + Duration::days(GRACE_DAYS) <= today;
        charged += row.amount;
        debt += due;
        if is_overdue {
            overdue += due;
            oldest = Some(oldest.map_or(row.period_start, |o: NaiveDate| o.min(row.period_start)));
        }
        periods.push(Period {
            row,
            paid,
            due,
            overdue: is_overdue,
        });
    }
    let days_overdue = oldest.map_or(0, |d| (today - d).num_days().max(0));
    (
        periods,
        Balance {
            charged,
            paid: paid_total.max(0),
            debt,
            overdue,
            advance: left,
            days_overdue,
        },
    )
}

/// Davri boshlangan, lekin hali yozilmagan hisoblarni yozadi (takror yozilmaydi). Yozilganlar soni qaytadi.
/// `student` berilsa — faqat shu o'quvchi uchun.
pub async fn accrue(db: &sqlx::PgPool, today: NaiveDate, student: Option<Uuid>) -> sqlx::Result<u64> {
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

// ───────────────────────── Ma'lumot olish ─────────────────────────

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Payment {
    pub id: Uuid,
    pub amount: i64,
    pub paid_at: NaiveDate,
    pub method: String,
    pub note: Option<String>,
    pub created_by_name: String,
    pub created_at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
    pub void_reason: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FeeRow {
    pub group_id: Uuid,
    pub group_name: String,
    pub course_name: String,
    pub status: String,
    pub monthly_fee: Option<i64>,
    pub billing_start: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct Billing {
    pub balance: Balance,
    pub grace_days: i64,
    pub period_days: i64,
    pub fees: Vec<FeeRow>,
    pub periods: Vec<Period>,
    pub payments: Vec<Payment>,
}

async fn periods_of(db: &sqlx::PgPool, student: Uuid) -> sqlx::Result<Vec<PeriodRow>> {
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

async fn paid_total(db: &sqlx::PgPool, student: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COALESCE(sum(amount), 0)::bigint FROM payments WHERE student_id = $1 AND voided_at IS NULL")
        .bind(student)
        .fetch_one(db)
        .await
}

async fn ensure_student(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<()> {
    crate::tenant::ensure_person(st, user, id).await?;
    let is_student: bool = sqlx::query_scalar("SELECT role = 'student' FROM persons WHERE id = $1")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    if !is_student {
        return Err(AppError::NotFound("O'quvchi"));
    }
    Ok(())
}

async fn billing_of(st: &AppState, student: Uuid) -> AppResult<Billing> {
    let today = st.today();
    accrue(&st.db, today, Some(student)).await?;
    let (periods, balance) = allocate(periods_of(&st.db, student).await?, paid_total(&st.db, student).await?, today);
    let fees = sqlx::query_as(
        "SELECT e.group_id, g.name AS group_name, c.name AS course_name, e.status, e.monthly_fee, e.billing_start
         FROM enrollments e JOIN groups g ON g.id = e.group_id JOIN courses c ON c.id = g.course_id
         WHERE e.student_id = $1 AND e.status IN ('active', 'frozen')
         ORDER BY g.name",
    )
    .bind(student)
    .fetch_all(&st.db)
    .await?;
    let payments = sqlx::query_as(
        "SELECT p.id, p.amount, p.paid_at, p.method, p.note, b.full_name AS created_by_name, p.created_at,
                p.voided_at, p.void_reason
         FROM payments p JOIN persons b ON b.id = p.created_by
         WHERE p.student_id = $1 ORDER BY p.paid_at DESC, p.created_at DESC",
    )
    .bind(student)
    .fetch_all(&st.db)
    .await?;
    Ok(Billing {
        balance,
        grace_days: GRACE_DAYS,
        period_days: PERIOD_DAYS,
        fees,
        periods,
        payments,
    })
}

/// GET /students/{id}/billing
pub async fn billing(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Billing>> {
    user.require(STAFF)?;
    ensure_student(&st, &user, id).await?;
    Ok(Json(billing_of(&st, id).await?))
}

// ───────────────────────── Narx ─────────────────────────

#[derive(Debug, Deserialize)]
pub struct FeeReq {
    /// Butun so'm. `null` yoki 0 — to'lov hisoblanmaydi
    pub monthly_fee: Option<i64>,
    /// Birinchi davr boshlanadigan sana (bo'sh bo'lsa — bugun). Faqat narx birinchi marta qo'yilganda
    pub billing_start: Option<NaiveDate>,
}

/// PUT /groups/{id}/students/{student_id}/fee
pub async fn set_fee(
    user: AuthUser,
    State(st): State<AppState>,
    Path((group_id, student_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FeeReq>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    crate::tenant::ensure_group(&st, &user, group_id).await?;
    ensure_student(&st, &user, student_id).await?;
    let fee = req.monthly_fee.filter(|f| *f != 0);
    if let Some(f) = fee
        && !(1..=MAX_AMOUNT).contains(&f)
    {
        return Err(AppError::bad("Oylik summa noto'g'ri"));
    }
    let today = st.today();
    if let Some(d) = req.billing_start
        && d > today + Duration::days(PERIOD_DAYS)
    {
        return Err(AppError::bad("To'lov boshlanadigan sana juda uzoq kelajakda"));
    }
    let mut tx = st.db.begin().await?;
    let cur: Option<(Uuid, String, Option<NaiveDate>)> =
        sqlx::query_as("SELECT id, status, billing_start FROM enrollments WHERE group_id = $1 AND student_id = $2 FOR UPDATE")
            .bind(group_id)
            .bind(student_id)
            .fetch_optional(&mut *tx)
            .await?;
    let (eid, status, start) = cur.ok_or_else(|| AppError::Conflict("O'quvchi bu guruhda emas".into()))?;
    if status != "active" && status != "frozen" {
        return Err(AppError::Conflict("O'quvchi bu guruhda emas".into()));
    }
    // Narx olib tashlansa davr bog'lanishi bekor; qayta qo'yilganda yangi davr boshlanadi (o'tib ketgan oylar yozilmaydi)
    let new_start = match (fee, start) {
        (None, _) => None,
        (Some(_), Some(s)) => Some(s),
        (Some(_), None) => Some(req.billing_start.unwrap_or(today)),
    };
    sqlx::query("UPDATE enrollments SET monthly_fee = $2, billing_start = $3 WHERE id = $1")
        .bind(eid)
        .bind(fee)
        .bind(new_start)
        .execute(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        user.id,
        "set_fee",
        "student",
        student_id,
        json!({ "group": group_id, "monthly_fee": fee, "billing_start": new_start }),
    )
    .await;
    tx.commit().await?;
    accrue(&st.db, today, Some(student_id)).await?;
    Ok(Json(json!({ "ok": true })))
}

// ───────────────────────── To'lov qabul qilish / bekor qilish ─────────────────────────

#[derive(Debug, Deserialize)]
pub struct PayReq {
    pub amount: i64,
    pub method: String,
    pub paid_at: Option<NaiveDate>,
    pub note: Option<String>,
}

/// POST /students/{id}/payments
pub async fn pay(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<PayReq>,
) -> AppResult<Json<Billing>> {
    user.require(STAFF)?;
    ensure_student(&st, &user, id).await?;
    if !(1..=MAX_AMOUNT).contains(&req.amount) {
        return Err(AppError::bad("To'lov summasi noto'g'ri"));
    }
    if !METHODS.contains(&req.method.as_str()) {
        return Err(AppError::bad("To'lov usuli noto'g'ri"));
    }
    let today = st.today();
    let paid_at = req.paid_at.unwrap_or(today);
    if paid_at > today {
        return Err(AppError::bad("To'lov sanasi kelajakda bo'lishi mumkin emas"));
    }
    let note = req.note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    if note.as_ref().is_some_and(|n| n.chars().count() > 300) {
        return Err(AppError::bad("Izoh juda uzun"));
    }
    let pid: Uuid = sqlx::query_scalar(
        "INSERT INTO payments (student_id, amount, paid_at, method, note, created_by)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
    )
    .bind(id)
    .bind(req.amount)
    .bind(paid_at)
    .bind(&req.method)
    .bind(&note)
    .bind(user.id)
    .fetch_one(&st.db)
    .await?;
    audit::log(
        &st.db,
        user.id,
        "payment",
        "student",
        id,
        json!({ "payment": pid, "amount": req.amount, "method": req.method, "paid_at": paid_at }),
    )
    .await;
    let b = billing_of(&st, id).await?;
    // Qarz yopilgan bo'lsa, hali yuborilmagan eslatmalar ketmasin
    if b.balance.overdue == 0 {
        sqlx::query(
            "UPDATE notification_jobs SET status = 'cancelled'
             WHERE kind = 'payment_due' AND student_id = $1 AND status = 'pending'",
        )
        .bind(id)
        .execute(&st.db)
        .await?;
    }
    Ok(Json(b))
}

#[derive(Debug, Deserialize)]
pub struct VoidReq {
    pub reason: String,
}

/// POST /payments/{id}/void
pub async fn void(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<VoidReq>,
) -> AppResult<Json<Billing>> {
    user.require(STAFF)?;
    let reason = req.reason.trim().to_string();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(AppError::bad("Bekor qilish sababini yozing (200 belgigacha)"));
    }
    let student: Uuid = sqlx::query_scalar("SELECT student_id FROM payments WHERE id = $1")
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("To'lov"))?;
    ensure_student(&st, &user, student).await?;
    let r = sqlx::query(
        "UPDATE payments SET voided_at = now(), voided_by = $2, void_reason = $3 WHERE id = $1 AND voided_at IS NULL",
    )
    .bind(id)
    .bind(user.id)
    .bind(&reason)
    .execute(&st.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::Conflict("To'lov allaqachon bekor qilingan".into()));
    }
    audit::log(&st.db, user.id, "payment_void", "student", student, json!({ "payment": id, "reason": reason })).await;
    Ok(Json(billing_of(&st, student).await?))
}

// ───────────────────────── Qarzdorlar ─────────────────────────

#[derive(Debug, Serialize)]
pub struct Debtor {
    pub student_id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub debt: i64,
    pub overdue: i64,
    pub days_overdue: i64,
    pub groups: Vec<String>,
}

#[derive(Debug, sqlx::FromRow)]
struct DebtRow {
    student_id: Uuid,
    full_name: String,
    phone: Option<String>,
    paid: i64,
    enrollment_id: Uuid,
    group_id: Uuid,
    group_name: String,
    period_no: i32,
    period_start: NaiveDate,
    amount: i64,
}

/// Muddati o'tgan qarzi bor o'quvchilar (eng ko'p qarzdan boshlab). Hisoblar avval yoziladi.
pub async fn debtors_of(st: &AppState, scope: Option<Uuid>) -> AppResult<Vec<Debtor>> {
    let today = st.today();
    accrue(&st.db, today, None).await?;
    let rows: Vec<DebtRow> = sqlx::query_as(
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
    .fetch_all(&st.db)
    .await?;
    let mut out = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        let sid = rows[i].student_id;
        let j = rows[i..].iter().position(|r| r.student_id != sid).map_or(rows.len(), |p| i + p);
        let chunk = &rows[i..j];
        let periods: Vec<PeriodRow> = chunk
            .iter()
            .map(|r| PeriodRow {
                enrollment_id: r.enrollment_id,
                group_id: r.group_id,
                group_name: r.group_name.clone(),
                period_no: r.period_no,
                period_start: r.period_start,
                amount: r.amount,
            })
            .collect();
        let (list, bal) = allocate(periods, chunk[0].paid, today);
        if bal.overdue > 0 {
            let mut groups: Vec<String> = list.iter().filter(|p| p.overdue).map(|p| p.row.group_name.clone()).collect();
            groups.dedup();
            groups.sort();
            groups.dedup();
            out.push(Debtor {
                student_id: sid,
                full_name: chunk[0].full_name.clone(),
                phone: chunk[0].phone.clone(),
                debt: bal.debt,
                overdue: bal.overdue,
                days_overdue: bal.days_overdue,
                groups,
            });
        }
        i = j;
    }
    out.sort_by(|a, b| b.overdue.cmp(&a.overdue).then(a.full_name.cmp(&b.full_name)));
    Ok(out)
}

/// GET /payments/debtors
pub async fn debtors(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<Debtor>>> {
    user.require(STAFF)?;
    Ok(Json(debtors_of(&st, user.scope()).await?))
}

// ───────────────────────── Ota-onaga eslatma ─────────────────────────

/// Bir ota-onaga shuncha kun ichida bir o'quvchi uchun qayta eslatma yuborilmaydi
const REMIND_COOLDOWN_DAYS: i32 = 3;

#[derive(Debug, Deserialize)]
pub struct RemindReq {
    /// Bo'sh yoki berilmasa — muddati o'tgan barcha o'quvchilar
    pub student_ids: Option<Vec<Uuid>>,
    /// `false` — faqat ko'rib chiqish (hech narsa yuborilmaydi); `true` — navbatga qo'yish
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Debug, Serialize)]
pub struct Sample {
    pub lang: String,
    pub student_name: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct RemindResult {
    pub confirmed: bool,
    /// Eslatma ketadigan o'quvchilar
    pub students: usize,
    /// Ketadigan xabarlar (ota-onalar soni)
    pub messages: usize,
    /// Faol ota-onasi yo'q (yoki xabar o'chirilgan) o'quvchilar
    pub skipped_no_parent: usize,
    /// So'nggi kunlarda allaqachon eslatma olgan ota-onalar
    pub skipped_recent: usize,
    pub cooldown_days: i32,
    /// Telegram xabarnomalari yoqilganmi (o'chiq bo'lsa xabarlar navbatda kutadi)
    pub telegram_enabled: bool,
    /// Har tildan bittadan namuna matn
    pub sample: Vec<Sample>,
}

#[derive(Debug, sqlx::FromRow)]
struct ParentRow {
    id: Uuid,
    student_id: Uuid,
    full_name: String,
    notify_text: bool,
    notify_voice: bool,
    language: Lang,
    recent: bool,
}

/// POST /payments/remind — muddati o'tgan o'quvchilarning ota-onalariga eslatma.
/// Avval `confirm: false` bilan ko'rib chiqiladi, menejer tasdiqlagach `confirm: true` navbatga qo'yadi.
pub async fn remind(user: AuthUser, State(st): State<AppState>, Json(req): Json<RemindReq>) -> AppResult<Json<RemindResult>> {
    user.require(STAFF)?;
    let mut debtors = debtors_of(&st, user.scope()).await?;
    if let Some(ids) = req.student_ids.as_ref().filter(|v| !v.is_empty()) {
        debtors.retain(|d| ids.contains(&d.student_id));
    }
    let ids: Vec<Uuid> = debtors.iter().map(|d| d.student_id).collect();
    let parents: Vec<ParentRow> = sqlx::query_as(
        "SELECT pc.id, pc.student_id, pc.full_name, pc.notify_text, pc.notify_voice, pc.language,
                EXISTS (SELECT 1 FROM notification_jobs j
                        WHERE j.parent_contact_id = pc.id AND j.kind = 'payment_due'
                          AND j.status IN ('pending', 'processing', 'sent')
                          AND j.created_at > now() - make_interval(days => $2)) AS recent
         FROM parent_contacts pc
         WHERE pc.student_id = ANY($1) AND pc.is_active AND (pc.notify_text OR pc.notify_voice)
         ORDER BY pc.created_at",
    )
    .bind(&ids)
    .bind(REMIND_COOLDOWN_DAYS)
    .fetch_all(&st.db)
    .await?;

    let mut tx = st.db.begin().await?;
    let (mut messages, mut skipped_recent) = (0usize, 0usize);
    let mut students = std::collections::HashSet::new();
    let mut with_parent = std::collections::HashSet::new();
    let mut sample: Vec<Sample> = Vec::new();
    for pr in &parents {
        with_parent.insert(pr.student_id);
        if pr.recent {
            skipped_recent += 1;
            continue;
        }
        let d = debtors.iter().find(|d| d.student_id == pr.student_id).expect("qarzdor ro'yxatda");
        let text = payment_text(&PaymentMessage {
            lang: pr.language,
            parent_name: &pr.full_name,
            student_name: &d.full_name,
            amount: d.overdue,
            center_name: st.cfg.center_name(pr.language),
        });
        if !sample.iter().any(|x| x.lang == pr.language.code()) {
            sample.push(Sample {
                lang: pr.language.code().to_string(),
                student_name: d.full_name.clone(),
                text: text.clone(),
            });
        }
        if req.confirm {
            sqlx::query(
                "INSERT INTO notification_jobs (kind, student_id, parent_contact_id, send_text, send_voice, text, send_after, language)
                 VALUES ('payment_due', $1, $2, $3, $4, $5, now(), $6)",
            )
            .bind(pr.student_id)
            .bind(pr.id)
            .bind(pr.notify_text)
            .bind(pr.notify_voice)
            .bind(&text)
            .bind(pr.language)
            .execute(&mut *tx)
            .await?;
        }
        messages += 1;
        students.insert(pr.student_id);
    }
    let skipped_no_parent = ids.iter().filter(|i| !with_parent.contains(i)).count();
    if req.confirm && messages > 0 {
        audit::log(
            &mut *tx,
            user.id,
            "payment_remind",
            "payments",
            user.id,
            json!({ "students": students.len(), "messages": messages }),
        )
        .await;
    }
    tx.commit().await?;
    Ok(Json(RemindResult {
        confirmed: req.confirm,
        students: students.len(),
        messages,
        skipped_no_parent,
        skipped_recent,
        cooldown_days: REMIND_COOLDOWN_DAYS,
        telegram_enabled: st.cfg.telegram_enabled,
        sample,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn row(start: &str, no: i32, amount: i64) -> PeriodRow {
        PeriodRow {
            enrollment_id: Uuid::nil(),
            group_id: Uuid::nil(),
            group_name: "G".into(),
            period_no: no,
            period_start: d(start),
            amount,
        }
    }

    #[test]
    fn partial_payments_roll_into_next_period() {
        // 300 000 / davr: 1-kun 150 000, ertasi 200 000 → 1-davr yopiladi, 50 000 keyingisiga o'tadi
        let rows = vec![row("2026-12-01", 0, 300_000), row("2026-12-31", 1, 300_000)];
        let (p, b) = allocate(rows.clone(), 150_000, d("2026-12-02"));
        assert_eq!((p[0].paid, p[0].due), (150_000, 150_000));
        assert_eq!(b.debt, 450_000);
        let (p, b) = allocate(rows, 350_000, d("2026-12-03"));
        assert_eq!((p[0].paid, p[0].due), (300_000, 0));
        assert_eq!((p[1].paid, p[1].due), (50_000, 250_000));
        assert_eq!((b.charged, b.paid, b.debt, b.advance), (600_000, 350_000, 250_000, 0));
    }

    #[test]
    fn overpayment_is_advance_and_overdue_respects_grace() {
        let rows = vec![row("2026-12-01", 0, 100_000)];
        let (_, b) = allocate(rows.clone(), 250_000, d("2026-12-20"));
        assert_eq!((b.debt, b.overdue, b.advance), (0, 0, 150_000));
        // to'lanmagan: davr boshidan GRACE_DAYS gacha qarz emas, keyin muddati o'tgan
        let (_, b) = allocate(rows.clone(), 0, d("2026-12-03"));
        assert_eq!((b.debt, b.overdue, b.days_overdue), (100_000, 0, 0));
        let (p, b) = allocate(rows, 0, d("2026-12-04"));
        assert!(p[0].overdue);
        assert_eq!((b.overdue, b.days_overdue), (100_000, 3));
    }

    #[test]
    fn oldest_period_is_paid_first_across_groups() {
        let rows = vec![row("2026-12-01", 0, 100_000), row("2026-12-05", 0, 200_000)];
        let (p, _) = allocate(rows, 150_000, d("2026-12-31"));
        assert_eq!((p[0].due, p[1].due), (0, 150_000));
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::{auth::Role, test_support as ts};
    use axum::extract::{Json, Path, State};
    use sqlx::PgPool;

    async fn enroll(db: &PgPool, group: Uuid, student: Uuid) {
        sqlx::query("INSERT INTO enrollments (group_id, student_id) VALUES ($1, $2)")
            .bind(group)
            .bind(student)
            .execute(db)
            .await
            .unwrap();
    }

    fn pay_req(amount: i64, method: &str) -> Json<PayReq> {
        Json(PayReq { amount, method: method.into(), paid_at: None, note: None })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn fee_charges_payments_and_void(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let student = ts::person_in(&db, Role::Student, "student1", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        enroll(&db, group, student.id).await;
        let sid = student.id;

        // Narx yo'q — hisob yo'q
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!(b.balance.charged, 0);
        // Narx qo'yilganda birinchi davr darhol hisoblanadi
        let fee = |f| Json(FeeReq { monthly_fee: Some(f), billing_start: None });
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(300_000)).await.unwrap();
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!((b.balance.charged, b.balance.debt, b.periods.len()), (300_000, 300_000, 1));
        // Takror hisob yozilmaydi
        assert_eq!(accrue(&db, st.today(), None).await.unwrap(), 0);
        // Qisman to'lov
        let b = pay(admin.clone(), State(st.clone()), Path(sid), pay_req(150_000, "cash")).await.unwrap().0;
        assert_eq!((b.balance.paid, b.balance.debt), (150_000, 150_000));
        // Narx o'zgarsa, yozilgan davrga ta'sir qilmaydi, keyingi davr yangi narxda yoziladi
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(500_000)).await.unwrap();
        let b = billing(admin.clone(), State(st.clone()), Path(sid)).await.unwrap().0;
        assert_eq!(b.balance.charged, 300_000);
        accrue(&db, st.today() + Duration::days(PERIOD_DAYS), None).await.unwrap();
        let amounts: Vec<i64> = sqlx::query_scalar("SELECT amount FROM charges WHERE student_id = $1 ORDER BY period_no")
            .bind(sid)
            .fetch_all(&db)
            .await
            .unwrap();
        assert_eq!(amounts, vec![300_000, 500_000]);
        // Bekor qilish: sababsiz mumkin emas; sabab bilan — to'lov hisobga olinmaydi; ikkinchi marta — xato
        let pid = b.payments[0].id;
        let reason = |r: &str| Json(VoidReq { reason: r.into() });
        assert!(void(admin.clone(), State(st.clone()), Path(pid), reason("  ")).await.is_err());
        let b = void(admin.clone(), State(st.clone()), Path(pid), reason("Xato kiritilgan")).await.unwrap().0;
        assert_eq!(b.balance.paid, 0);
        assert!(void(admin.clone(), State(st.clone()), Path(pid), reason("yana")).await.is_err());
        // Noto'g'ri qiymatlar
        for (amount, method) in [(0, "cash"), (-5, "cash"), (10, "bitcoin")] {
            assert!(pay(admin.clone(), State(st.clone()), Path(sid), pay_req(amount, method)).await.is_err());
        }
        let future = Json(PayReq { amount: 1, method: "card".into(), paid_at: Some(st.today() + Duration::days(1)), note: None });
        assert!(pay(admin.clone(), State(st.clone()), Path(sid), future).await.is_err());
        // Narx olib tashlansa hisob to'xtaydi, guruhdan chiqsa ham
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), Json(FeeReq { monthly_fee: None, billing_start: None })).await.unwrap();
        assert_eq!(accrue(&db, st.today() + Duration::days(400), None).await.unwrap(), 0);
        let _ = set_fee(admin.clone(), State(st.clone()), Path((group, sid)), fee(100_000)).await.unwrap();
        sqlx::query("UPDATE enrollments SET status = 'left' WHERE group_id = $1").bind(group).execute(&db).await.unwrap();
        assert_eq!(accrue(&db, st.today() + Duration::days(400), None).await.unwrap(), 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn roles_and_tenants_are_enforced(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let a1 = ts::person(&db, Role::Admin, "admin1").await;
        let a2 = ts::person(&db, Role::Admin, "admin2").await;
        let manager = ts::person_in(&db, Role::Manager, "manager1", a1.tenant).await;
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", a1.tenant).await;
        let student = ts::person_in(&db, Role::Student, "student1", a1.tenant).await;
        let sid = student.id;
        // O'qituvchi va o'quvchi ko'ra olmaydi va to'lov qabul qila olmaydi
        assert!(billing(teacher.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(billing(student.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(pay(teacher.clone(), State(st.clone()), Path(sid), pay_req(1000, "cash")).await.is_err());
        assert!(debtors(teacher.clone(), State(st.clone())).await.is_err());
        // Boshqa admin (boshqa tenant) ko'ra olmaydi
        assert!(billing(a2.clone(), State(st.clone()), Path(sid)).await.is_err());
        assert!(pay(a2.clone(), State(st.clone()), Path(sid), pay_req(1000, "cash")).await.is_err());
        // Admin va menejer ishlay oladi
        assert!(billing(a1.clone(), State(st.clone()), Path(sid)).await.is_ok());
        assert!(pay(manager.clone(), State(st.clone()), Path(sid), pay_req(1000, "transfer")).await.is_ok());
        // O'quvchi bo'lmagan odam uchun to'lov yo'q
        assert!(billing(a1.clone(), State(st.clone()), Path(teacher.id)).await.is_err());
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn debtors_list_only_overdue(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let s1 = ts::person_in(&db, Role::Student, "debtor", Some(tenant)).await;
        let s2 = ts::person_in(&db, Role::Student, "payer", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        let start = st.today() - Duration::days(10);
        for s in [&s1, &s2] {
            sqlx::query("INSERT INTO enrollments (group_id, student_id, monthly_fee, billing_start) VALUES ($1, $2, 200000, $3)")
                .bind(group)
                .bind(s.id)
                .bind(start)
                .execute(&db)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO payments (student_id, amount, method, created_by) VALUES ($1, 200000, 'cash', $2)")
            .bind(s2.id)
            .bind(admin.id)
            .execute(&db)
            .await
            .unwrap();
        let list = debtors(admin.clone(), State(st.clone())).await.unwrap().0;
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].student_id, list[0].overdue, list[0].days_overdue), (s1.id, 200_000, 10));
        // Boshqa tenant ko'rmaydi
        let other = ts::person(&db, Role::Admin, "other").await;
        assert!(debtors(other, State(st)).await.unwrap().0.is_empty());
    }

    async fn parent(db: &PgPool, student: Uuid, name: &str, lang: &str, text: bool, voice: bool) {
        sqlx::query(
            "INSERT INTO parent_contacts (student_id, full_name, phone, language, notify_text, notify_voice)
             VALUES ($1, $2, '+998901112233', $3, $4, $5)",
        )
        .bind(student)
        .bind(name)
        .bind(lang)
        .bind(text)
        .bind(voice)
        .execute(db)
        .await
        .unwrap();
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn reminders_preview_confirm_cooldown_and_cancel(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let tenant = admin.tenant.unwrap();
        let teacher = ts::person_in(&db, Role::Teacher, "teacher1", Some(tenant)).await;
        let course = ts::course_in(&db, tenant).await;
        let group = ts::group(&db, course, teacher.id, admin.id, "active", st.today(), 10).await;
        let start = st.today() - Duration::days(10);
        let mut students = Vec::new();
        for login in ["debtor1", "debtor2", "debtor3"] {
            let s = ts::person_in(&db, Role::Student, login, Some(tenant)).await;
            sqlx::query("INSERT INTO enrollments (group_id, student_id, monthly_fee, billing_start) VALUES ($1, $2, 250000, $3)")
                .bind(group)
                .bind(s.id)
                .bind(start)
                .execute(&db)
                .await
                .unwrap();
            students.push(s);
        }
        // 1-qarzdor: ikki tilda ota-ona; 2-qarzdor: ota-onasi yo'q; 3-qarzdor: xabar o'chirilgan ota-ona
        parent(&db, students[0].id, "Ota Uz", "uz", true, true).await;
        parent(&db, students[0].id, "Ota Ru", "ru", true, false).await;
        parent(&db, students[2].id, "Ota Off", "uz", false, false).await;

        let ask = |confirm: bool, ids: Option<Vec<Uuid>>| Json(RemindReq { student_ids: ids, confirm });
        // Ko'rib chiqish: hech narsa yuborilmaydi
        let r = remind(admin.clone(), State(st.clone()), ask(false, None)).await.unwrap().0;
        assert_eq!((r.students, r.messages, r.skipped_no_parent, r.skipped_recent), (1, 2, 2, 0));
        assert_eq!(r.sample.len(), 2);
        assert!(r.sample.iter().any(|s| s.lang == "uz" && s.text.contains("250 000 so'm")));
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_jobs").fetch_one(&db).await.unwrap();
        assert_eq!(n, 0);
        // Tasdiq: ikkita xabar navbatga tushadi (har ota-ona o'z tilida, o'z sozlamasi bilan)
        let r = remind(admin.clone(), State(st.clone()), ask(true, None)).await.unwrap().0;
        assert!(r.confirmed && r.messages == 2);
        let rows: Vec<(String, String, bool, bool, String)> = sqlx::query_as(
            "SELECT kind, language, send_text, send_voice, status FROM notification_jobs ORDER BY language",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(
            rows,
            vec![
                ("payment_due".to_string(), "ru".to_string(), true, false, "pending".to_string()),
                ("payment_due".to_string(), "uz".to_string(), true, true, "pending".to_string()),
            ]
        );
        // Takror: shu kunlarda qayta yuborilmaydi
        let r = remind(admin.clone(), State(st.clone()), ask(true, None)).await.unwrap().0;
        assert_eq!((r.messages, r.skipped_recent), (0, 2));
        // Tanlangan o'quvchi bilan cheklash
        let r = remind(admin.clone(), State(st.clone()), ask(false, Some(vec![students[1].id]))).await.unwrap().0;
        assert_eq!((r.students, r.messages, r.skipped_no_parent), (0, 0, 1));
        // To'lov qarzni yopsa, kutilayotgan eslatma bekor bo'ladi
        let _ = pay(admin.clone(), State(st.clone()), Path(students[0].id), pay_req(250_000, "cash")).await.unwrap();
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM notification_jobs WHERE status = 'pending'")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(pending, 0);
        // Ruxsat: o'qituvchi yubora olmaydi, boshqa tenant o'quvchilarini ko'rmaydi
        assert!(remind(teacher.clone(), State(st.clone()), ask(true, None)).await.is_err());
        let other = ts::person(&db, Role::Admin, "other").await;
        let r = remind(other, State(st.clone()), ask(true, None)).await.unwrap().0;
        assert_eq!((r.students, r.messages), (0, 0));
    }
}
