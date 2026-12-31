//! Darslar va yo'qlama.
//!
//! Yo'qlama qoidalari:
//! - Yo'qlamani **faqat o'qituvchi** qiladi: o'zining darsini va faqat dars vaqtida
//!   (boshlanishidan tugaganidan keyin `ATTENDANCE_GRACE_MINUTES` daqiqagacha). Oyna yopilgach qulflanadi.
//! - Owner/admin/manager yo'qlamani faqat ko'ra oladi — belgilay ham, tuzata ham olmaydi.
//! - "absent" belgilanganda ota-onaga xabar navbatga qo'yiladi (`notification_jobs`),
//!   NOTIFY_DELAY_MINUTES dan keyin yuboriladi. Agar shu orada "present"ga o'zgartirilsa — bekor qilinadi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};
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
           AND ($3::uuid IS NULL OR g.tenant_id = $3)
         ORDER BY l.start_time",
    )
    .bind(st.today())
    .bind(teacher)
    .bind(user.scope())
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
    crate::tenant::ensure_lesson(&st, &user, id).await?;
    if let Some(t) = req.teacher_id {
        crate::tenant::ensure_person(&st, &user, t).await?;
    }
    if let Some(r) = req.room_id {
        crate::tenant::ensure_room(&st, &user, r).await?;
    }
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
    end_time: NaiveTime,
    status: String,
    course_name: String,
    group_name: String,
}

/// Dars tugagandan keyin yo'qlama yana shuncha daqiqa ochiq turadi (oxirgi daqiqada ulgurmaganlar uchun)
const ATTENDANCE_GRACE_MINUTES: i64 = 30;

async fn lesson_info(st: &AppState, id: Uuid) -> AppResult<LessonInfo> {
    sqlx::query_as(
        "SELECT l.id, l.group_id, l.teacher_id, l.date, l.start_time, l.end_time, l.status, c.name AS course_name, g.name AS group_name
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

/// Yo'qlama oynasi ochiqmi: dars boshlanganidan tugaganidan keyin `ATTENDANCE_GRACE_MINUTES` gacha
fn in_attendance_window(l: &LessonInfo, now: NaiveDateTime) -> bool {
    let start = l.date.and_time(l.start_time);
    let end = l.date.and_time(l.end_time) + Duration::minutes(ATTENDANCE_GRACE_MINUTES);
    now >= start && now <= end
}

/// Yo'qlamani faqat shu darsning o'qituvchisi va faqat dars vaqtida belgilaydi
fn can_edit(user: &AuthUser, l: &LessonInfo, now: NaiveDateTime) -> bool {
    l.status != "cancelled" && user.role == Role::Teacher && l.teacher_id == user.id && in_attendance_window(l, now)
}

pub async fn get_attendance(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<AttendanceSheet>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    crate::tenant::ensure_lesson(&st, &user, id).await?;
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
        editable: can_edit(&user, &l, st.now_local()),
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
    // Yo'qlamani faqat o'qituvchi belgilaydi (owner/admin/menejer — faqat ko'radi)
    user.require(&[Role::Teacher])?;
    crate::tenant::ensure_lesson(&st, &user, id).await?;
    let l = lesson_info(&st, id).await?;
    if l.teacher_id != user.id {
        return Err(AppError::Forbidden);
    }
    if l.status == "cancelled" {
        return Err(AppError::Conflict("Dars bekor qilingan".into()));
    }
    if !can_edit(&user, &l, st.now_local()) {
        let window = format!(
            "{}–{}",
            l.start_time.format("%H:%M"),
            (l.date.and_time(l.end_time) + Duration::minutes(ATTENDANCE_GRACE_MINUTES)).time().format("%H:%M")
        );
        return Err(AppError::Conflict(format!(
            "Yo'qlama faqat dars vaqtida qilinadi: {} {}",
            l.date.format("%d.%m.%Y"),
            window
        )));
    }
    let today = st.today();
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

#[cfg(test)]
mod tests {
    use axum::{
        Json,
        extract::{Path, State},
    };
    use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
    use sqlx::PgPool;
    use uuid::Uuid;

    use super::*;
    use crate::test_support as ts;

    fn info(date: &str, start: (u32, u32), end: (u32, u32)) -> LessonInfo {
        LessonInfo {
            id: Uuid::nil(),
            group_id: Uuid::nil(),
            teacher_id: Uuid::nil(),
            date: date.parse().unwrap(),
            start_time: NaiveTime::from_hms_opt(start.0, start.1, 0).unwrap(),
            end_time: NaiveTime::from_hms_opt(end.0, end.1, 0).unwrap(),
            status: "scheduled".into(),
            course_name: "K".into(),
            group_name: "G".into(),
        }
    }

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn attendance_window_is_lesson_time_plus_grace() {
        let l = info("2026-12-21", (10, 0), (12, 0));
        assert!(!in_attendance_window(&l, at("2026-12-21 09:59")), "dars boshlanmagan");
        assert!(in_attendance_window(&l, at("2026-12-21 10:00")));
        assert!(in_attendance_window(&l, at("2026-12-21 11:30")));
        assert!(in_attendance_window(&l, at("2026-12-21 12:30")), "tugagach 30 daqiqagacha");
        assert!(!in_attendance_window(&l, at("2026-12-21 12:31")));
        assert!(!in_attendance_window(&l, at("2026-12-22 10:30")), "ertasi kuni — yopiq");
    }

    async fn lesson_for(db: &PgPool, teacher: &AuthUser, admin: Uuid, date: NaiveDate, start: &str, end: &str) -> Uuid {
        let c = ts::course_in(db, admin).await;
        let m = ts::person_in(db, Role::Manager, &format!("m{}", Uuid::new_v4().simple()), Some(admin)).await;
        let g = ts::group(db, c, teacher.id, m.id, "active", date, 10).await;
        sqlx::query_scalar(
            "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id)
             VALUES ($1, 1, $2, $3::time, $4::time, $5) RETURNING id",
        )
        .bind(g)
        .bind(date)
        .bind(start)
        .bind(end)
        .bind(teacher.id)
        .fetch_one(db)
        .await
        .unwrap()
    }

    fn marks(student: Uuid) -> Json<MarkReq> {
        Json(MarkReq { items: vec![MarkItem { student_id: student, status: "absent".into() }] })
    }

    /// Yo'qlamani faqat dars o'qituvchisi va faqat dars vaqtida qiladi; qolganlar faqat ko'radi
    #[sqlx::test(migrations = "../../migrations")]
    async fn only_the_lessons_teacher_marks_attendance_during_the_lesson(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;
        let teacher = ts::person_in(&db, Role::Teacher, "teach", Some(admin.id)).await;
        let other = ts::person_in(&db, Role::Teacher, "teach2", Some(admin.id)).await;
        let manager = ts::person_in(&db, Role::Manager, "men", Some(admin.id)).await;
        let student = ts::person_in(&db, Role::Student, "stud", Some(admin.id)).await;
        let today = st.today();

        // Bugun kun bo'yi davom etadigan dars — oyna doim ochiq
        let open = lesson_for(&db, &teacher, admin.id, today, "00:00", "23:59").await;
        sqlx::query("INSERT INTO enrollments (group_id, student_id) SELECT group_id, $2 FROM lessons WHERE id = $1")
            .bind(open)
            .bind(student.id)
            .execute(&db)
            .await
            .unwrap();
        let Json(sheet) = get_attendance(teacher.clone(), State(st.clone()), Path(open)).await.unwrap();
        assert!(sheet.editable);
        assert!(mark_attendance(teacher.clone(), State(st.clone()), Path(open), marks(student.id)).await.is_ok());

        // Owner/admin/menejer belgilay ham, tuzata ham olmaydi — faqat ko'radi
        for who in [&admin, &manager] {
            let r = mark_attendance(who.clone(), State(st.clone()), Path(open), marks(student.id)).await;
            assert!(matches!(r, Err(AppError::Forbidden)), "{:?} yo'qlama qila olmaydi", who.role);
            let Json(sheet) = get_attendance(who.clone(), State(st.clone()), Path(open)).await.unwrap();
            assert!(!sheet.editable);
        }
        // Boshqa o'qituvchi (o'z darsi emas)
        let r = mark_attendance(other.clone(), State(st.clone()), Path(open), marks(student.id)).await;
        assert!(matches!(r, Err(AppError::Forbidden)));

        // O'tgan kundagi dars — oyna yopilgan, o'qituvchi ham belgilay olmaydi
        let past = lesson_for(&db, &teacher, admin.id, today - Duration::days(1), "10:00", "12:00").await;
        let r = mark_attendance(teacher.clone(), State(st.clone()), Path(past), marks(student.id)).await;
        assert!(matches!(r, Err(AppError::Conflict(_))));
        // Kelajakdagi dars — hali boshlanmagan
        let future = lesson_for(&db, &teacher, admin.id, today + Duration::days(1), "10:00", "12:00").await;
        let r = mark_attendance(teacher.clone(), State(st.clone()), Path(future), marks(student.id)).await;
        assert!(matches!(r, Err(AppError::Conflict(_))));
    }
}
