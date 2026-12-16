//! Darslar va yo'qlama.
//!
//! Yo'qlama qoidalari:
//! - O'qituvchi faqat o'z darsini va faqat dars kuni belgilaydi (keyin qulflanadi).
//! - Owner/admin/manager istalgan vaqtda tuzata oladi (audit log'ga yoziladi).
//! - "absent" belgilanganda ota-onaga xabar navbatga qo'yiladi (`notification_jobs`),
//!   NOTIFY_DELAY_MINUTES dan keyin yuboriladi. Agar shu orada "present"ga o'zgartirilsa — bekor qilinadi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{Duration, NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, STAFF},
    domain::messages::{AbsenceMessage, absence_text},
    error::{AppError, AppResult},
    i18n::Lang,
    modules::audit,
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TodayLesson {
    pub id: Uuid,
    pub group_id: Uuid,
    pub group_name: String,
    pub course_name: String,
    pub teacher_name: String,
    pub room_name: Option<String>,
    pub lesson_no: i32,
    pub total_lessons: i32,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub status: String,
    pub students_count: i64,
    pub marked: bool,
}

pub async fn today(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<TodayLesson>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let teacher = (user.role == Role::Teacher).then_some(user.id);
    let rows = sqlx::query_as(
        "SELECT l.id, l.group_id, g.name AS group_name, c.name AS course_name, t.full_name AS teacher_name,
                r.name AS room_name, l.lesson_no, g.total_lessons, l.date, l.start_time, l.end_time, l.status,
                (SELECT count(*) FROM enrollments e WHERE e.group_id = g.id AND e.status = 'active') AS students_count,
                EXISTS (SELECT 1 FROM attendance a WHERE a.lesson_id = l.id) AS marked
         FROM lessons l
         JOIN groups g ON g.id = l.group_id
         JOIN courses c ON c.id = g.course_id
         JOIN persons t ON t.id = l.teacher_id
         LEFT JOIN rooms r ON r.id = l.room_id
         WHERE l.date = $1 AND ($2::uuid IS NULL OR l.teacher_id = $2)
         ORDER BY l.start_time",
    )
    .bind(st.today())
    .bind(teacher)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Debug, Deserialize)]
pub struct UpdateLesson {
    /// "cancelled" | "scheduled" | "completed"
    pub status: Option<String>,
    pub date: Option<NaiveDate>,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    /// O'rinbosar o'qituvchi
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
}

/// Darsni ko'chirish, bekor qilish yoki o'rinbosar o'qituvchi qo'yish
pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateLesson>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    if let Some(s) = &req.status
        && !["scheduled", "completed", "cancelled"].contains(&s.as_str())
    {
        return Err(AppError::bad("Noto'g'ri status"));
    }
    let res = sqlx::query(
        "UPDATE lessons SET status = COALESCE($2, status), date = COALESCE($3, date),
                start_time = COALESCE($4, start_time), end_time = COALESCE($5, end_time),
                teacher_id = COALESCE($6, teacher_id), room_id = COALESCE($7, room_id)
         WHERE id = $1",
    )
    .bind(id)
    .bind(&req.status)
    .bind(req.date)
    .bind(req.start_time)
    .bind(req.end_time)
    .bind(req.teacher_id)
    .bind(req.room_id)
    .execute(&st.db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Dars"));
    }
    audit::log(
        &st.db,
        user.id,
        "update",
        "lesson",
        id,
        json!({ "status": req.status, "date": req.date }),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, sqlx::FromRow)]
struct LessonInfo {
    id: Uuid,
    group_id: Uuid,
    teacher_id: Uuid,
    date: NaiveDate,
    start_time: NaiveTime,
    status: String,
    course_name: String,
    group_name: String,
}

async fn lesson_info(st: &AppState, id: Uuid) -> AppResult<LessonInfo> {
    sqlx::query_as(
        "SELECT l.id, l.group_id, l.teacher_id, l.date, l.start_time, l.status, c.name AS course_name, g.name AS group_name
         FROM lessons l JOIN groups g ON g.id = l.group_id JOIN courses c ON c.id = g.course_id WHERE l.id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound("Dars"))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AttendanceRow {
    pub student_id: Uuid,
    pub full_name: String,
    pub status: Option<String>,
    pub has_parent_telegram: bool,
}

#[derive(Debug, Serialize)]
pub struct AttendanceSheet {
    pub lesson_id: Uuid,
    pub group_name: String,
    pub course_name: String,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub editable: bool,
    pub rows: Vec<AttendanceRow>,
}

fn can_edit(user: &AuthUser, l: &LessonInfo, today: NaiveDate) -> bool {
    if l.status == "cancelled" {
        return false;
    }
    if user.role.is_staff() {
        return true;
    }
    user.role == Role::Teacher && l.teacher_id == user.id && l.date == today
}

pub async fn get_attendance(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<AttendanceSheet>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let l = lesson_info(&st, id).await?;
    if user.role == Role::Teacher && l.teacher_id != user.id {
        return Err(AppError::Forbidden);
    }
    let rows = sqlx::query_as(
        "SELECT p.id AS student_id, p.full_name, a.status,
                EXISTS (SELECT 1 FROM parent_contacts pc WHERE pc.student_id = p.id AND pc.is_active
                        AND pc.telegram_username IS NOT NULL) AS has_parent_telegram
         FROM enrollments e
         JOIN persons p ON p.id = e.student_id
         LEFT JOIN attendance a ON a.lesson_id = $1 AND a.student_id = e.student_id
         WHERE e.group_id = $2 AND e.joined_at <= $3 AND (e.status = 'active' OR a.status IS NOT NULL)
         ORDER BY p.full_name",
    )
    .bind(id)
    .bind(l.group_id)
    .bind(l.date)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(AttendanceSheet {
        lesson_id: l.id,
        editable: can_edit(&user, &l, st.today()),
        group_name: l.group_name,
        course_name: l.course_name,
        date: l.date,
        start_time: l.start_time,
        rows,
    }))
}

#[derive(Debug, Deserialize)]
pub struct MarkItem {
    pub student_id: Uuid,
    /// present | absent | late | excused
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct MarkReq {
    pub items: Vec<MarkItem>,
}

pub async fn mark_attendance(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<MarkReq>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let l = lesson_info(&st, id).await?;
    let today = st.today();
    if !can_edit(&user, &l, today) {
        return Err(if user.role == Role::Teacher && l.teacher_id == user.id {
            AppError::Conflict("Yo'qlama faqat dars kuni qilinadi. Tuzatish uchun managerga murojaat qiling".into())
        } else {
            AppError::Forbidden
        });
    }
    for it in &req.items {
        if !["present", "absent", "late", "excused"].contains(&it.status.as_str()) {
            return Err(AppError::bad(format!("Noto'g'ri status: {}", it.status)));
        }
    }

    let cfg = st.cfg.clone();
    let send_after = chrono::Utc::now() + Duration::minutes(st.cfg.notify_delay_minutes);
    let mut tx = st.db.begin().await?;
    let mut queued = 0u64;

    for it in &req.items {
        // Faqat shu guruh o'quvchisini belgilash mumkin
        let enrolled: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM enrollments WHERE group_id=$1 AND student_id=$2)")
                .bind(l.group_id)
                .bind(it.student_id)
                .fetch_one(&mut *tx)
                .await?;
        if !enrolled {
            return Err(AppError::bad("O'quvchi bu guruhda emas"));
        }
        sqlx::query(
            "INSERT INTO attendance (lesson_id, student_id, status, marked_by) VALUES ($1,$2,$3,$4)
             ON CONFLICT (lesson_id, student_id) DO UPDATE SET status = EXCLUDED.status, marked_by = EXCLUDED.marked_by, marked_at = now()",
        )
        .bind(id)
        .bind(it.student_id)
        .bind(&it.status)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;

        if it.status == "absent" && l.date == today {
            queued += enqueue_absence(&mut tx, &l, it.student_id, &cfg, send_after).await?;
        } else {
            // Xato tuzatildi — hali yuborilmagan xabarlarni bekor qilamiz
            sqlx::query(
                "UPDATE notification_jobs SET status = 'cancelled'
                 WHERE lesson_id = $1 AND student_id = $2 AND status = 'pending'",
            )
            .bind(id)
            .bind(it.student_id)
            .execute(&mut *tx)
            .await?;
        }
    }
    // Dars o'tdi deb belgilaymiz
    sqlx::query("UPDATE lessons SET status = 'completed' WHERE id = $1 AND status = 'scheduled'")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if user.role.is_staff() && l.teacher_id != user.id {
        audit::log(
            &mut *tx,
            user.id,
            "attendance_edit",
            "lesson",
            id,
            json!({ "items": req.items.len() }),
        )
        .await;
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "notifications_queued": queued })))
}

async fn enqueue_absence(
    tx: &mut sqlx::PgConnection,
    l: &LessonInfo,
    student_id: Uuid,
    cfg: &crate::config::Config,
    send_after: chrono::DateTime<chrono::Utc>,
) -> AppResult<u64> {
    let student_name: String = sqlx::query_scalar("SELECT full_name FROM persons WHERE id = $1")
        .bind(student_id)
        .fetch_one(&mut *tx)
        .await?;
    let parents: Vec<(Uuid, String, bool, bool, Lang)> = sqlx::query_as(
        "SELECT id, full_name, notify_text, notify_voice, language FROM parent_contacts
         WHERE student_id = $1 AND is_active AND (notify_text OR notify_voice)",
    )
    .bind(student_id)
    .fetch_all(&mut *tx)
    .await?;
    let mut n = 0;
    for (pid, parent_name, t, v, lang) in parents {
        // Xabar ota-onaning tilida (panel foydalanuvchisining tilida emas)
        let text = absence_text(&AbsenceMessage {
            lang,
            parent_name: &parent_name,
            student_name: &student_name,
            course_name: &l.course_name,
            date: l.date,
            start_time: l.start_time,
            center_name: cfg.center_name(lang),
        });
        let r = sqlx::query(
            "INSERT INTO notification_jobs (student_id, parent_contact_id, lesson_id, send_text, send_voice, text, send_after, language)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
             ON CONFLICT (parent_contact_id, lesson_id) DO UPDATE
               SET status = 'pending', send_after = EXCLUDED.send_after, text = EXCLUDED.text, language = EXCLUDED.language
               WHERE notification_jobs.status = 'cancelled'",
        )
        .bind(student_id)
        .bind(pid)
        .bind(l.id)
        .bind(t)
        .bind(v)
        .bind(text)
        .bind(send_after)
        .bind(lang)
        .execute(&mut *tx)
        .await?;
        n += r.rows_affected();
    }
    Ok(n)
}
