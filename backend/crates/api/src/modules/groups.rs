//! Guruhlar: kursning aniq oqimi (o'qituvchi, xona, jadval, o'quvchilar).
//! `start` — dars kunlarini generatsiya qiladi (domain::schedule) va to'qnashuvlarni tekshiradi.

use std::collections::HashSet;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, STAFF},
    domain::schedule::generate_lesson_dates,
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct GroupRow {
    pub id: Uuid,
    pub name: String,
    pub course_id: Uuid,
    pub course_name: String,
    pub teacher_id: Uuid,
    pub teacher_name: String,
    /// Guruhga mas'ul menejer (owner/admin/manager)
    pub manager_id: Uuid,
    pub manager_name: String,
    pub room_id: Option<Uuid>,
    pub room_name: Option<String>,
    /// Guruh o'tadigan tuman (filial), bo'sh bo'lishi mumkin
    pub district: Option<String>,
    pub start_date: NaiveDate,
    pub week_days: Vec<i16>,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub total_lessons: i32,
    pub capacity: i32,
    pub status: String,
    pub is_open_for_enrollment: bool,
    pub students_count: i64,
    pub lessons_done: i64,
    pub end_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
}

const GROUP_SELECT: &str = "
    SELECT g.id, g.name, g.course_id, c.name AS course_name, g.teacher_id, t.full_name AS teacher_name,
           g.manager_id, m.full_name AS manager_name, g.room_id, r.name AS room_name, g.district, g.start_date, g.week_days, g.start_time, g.end_time,
           g.total_lessons, g.capacity, g.status, g.is_open_for_enrollment,
           (SELECT count(*) FROM enrollments e WHERE e.group_id = g.id AND e.status = 'active') AS students_count,
           (SELECT count(*) FROM lessons l WHERE l.group_id = g.id AND l.status = 'completed') AS lessons_done,
           (SELECT max(l.date) FROM lessons l WHERE l.group_id = g.id AND l.status <> 'cancelled') AS end_date,
           g.created_at
    FROM groups g
    JOIN courses c ON c.id = g.course_id
    JOIN persons t ON t.id = g.teacher_id
    JOIN persons m ON m.id = g.manager_id
    LEFT JOIN rooms r ON r.id = g.room_id";

#[derive(Debug, Deserialize)]
pub struct ListQuery {
    /// Faqat shu o'qituvchining guruhlari (o'qituvchi sahifasi uchun). O'qituvchi rolida har doim o'zi.
    pub teacher_id: Option<Uuid>,
}

pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<GroupRow>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let teacher = if user.role == Role::Teacher { Some(user.id) } else { q.teacher_id };
    let rows = sqlx::query_as(&format!(
        "{GROUP_SELECT} WHERE ($1::uuid IS NULL OR g.teacher_id = $1)
           AND ($2::uuid IS NULL OR g.tenant_id = $2) ORDER BY g.created_at DESC"
    ))
    .bind(teacher)
    .bind(user.scope())
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

async fn fetch_group(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<GroupRow> {
    sqlx::query_as(&format!("{GROUP_SELECT} WHERE g.id = $1 AND ($2::uuid IS NULL OR g.tenant_id = $2)"))
        .bind(id)
        .bind(user.scope())
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Guruh"))
}

pub async fn get_one(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<GroupRow>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let g = fetch_group(&st, &user, id).await?;
    if user.role == Role::Teacher && g.teacher_id != user.id {
        return Err(AppError::Forbidden);
    }
    Ok(Json(g))
}

#[derive(Debug, Deserialize)]
pub struct CreateGroup {
    pub course_id: Uuid,
    pub name: String,
    pub teacher_id: Uuid,
    /// Mas'ul menejer. Menejer yaratsa — doim o'zi; owner/admin tanlaydi (bo'sh bo'lsa — o'zi).
    pub manager_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub district: Option<String>,
    pub start_date: NaiveDate,
    pub week_days: Vec<i16>,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    /// Bo'sh bo'lsa kursdagi `total_lessons` olinadi
    pub total_lessons: Option<i32>,
    pub capacity: Option<i32>,
}

/// Mas'ul menejer bo'la oladi: faol owner, admin yoki menejer
/// `tenant` — guruh tenant'i: mas'ul va o'qituvchi shu admin'ning odami bo'lishi shart (NULL — cheklovsiz)
async fn ensure_manager(st: &AppState, id: Uuid, tenant: Option<Uuid>) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persons WHERE id = $1 AND role IN ('owner','admin','manager')
                        AND status = 'active' AND deleted_at IS NULL AND ($2::uuid IS NULL OR tenant_id = $2))",
    )
    .bind(id)
    .bind(tenant)
    .fetch_one(&st.db)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(AppError::bad("Tanlangan odam faol menejer emas"))
    }
}

/// Guruh menejerini aniqlash: menejer — faqat o'zi; owner/admin — tanlagani yoki o'zi
fn resolve_manager(user: &AuthUser, requested: Option<Uuid>) -> AppResult<Uuid> {
    match (user.role, requested) {
        (Role::Manager, Some(m)) if m != user.id => Err(AppError::Forbidden),
        (Role::Manager, _) | (_, None) => Ok(user.id),
        (_, Some(m)) => Ok(m),
    }
}

async fn ensure_teacher(st: &AppState, id: Uuid, tenant: Option<Uuid>) -> AppResult<()> {
    let ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persons WHERE id = $1 AND role = 'teacher' AND status = 'active'
                        AND deleted_at IS NULL AND ($2::uuid IS NULL OR tenant_id = $2))",
    )
    .bind(id)
    .bind(tenant)
    .fetch_one(&st.db)
    .await?;
    if ok {
        Ok(())
    } else {
        Err(AppError::bad("Tanlangan odam faol o'qituvchi emas"))
    }
}

pub async fn create(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CreateGroup>,
) -> AppResult<Json<GroupRow>> {
    user.require(STAFF)?;
    if req.end_time <= req.start_time {
        return Err(AppError::bad("Tugash vaqti boshlanish vaqtidan keyin bo'lishi kerak"));
    }
    if req.week_days.is_empty() || req.week_days.iter().any(|d| !(1..=7).contains(d)) {
        return Err(AppError::bad(
            "Hafta kunlari 1..7 oralig'ida va kamida bitta bo'lishi kerak",
        ));
    }
    // Kurs o'z tenant'ida bo'lishi shart; guruh, o'qituvchi, mas'ul va xona — kursning tenant'i ichida
    let (course_lessons, tenant): (i32, Option<Uuid>) =
        sqlx::query_as("SELECT total_lessons, tenant_id FROM courses WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)")
            .bind(req.course_id)
            .bind(user.scope())
            .fetch_optional(&st.db)
            .await?
            .ok_or(AppError::NotFound("Kurs"))?;
    ensure_teacher(&st, req.teacher_id, tenant).await?;
    let manager_id = resolve_manager(&user, req.manager_id)?;
    ensure_manager(&st, manager_id, tenant).await?;
    if let Some(r) = req.room_id {
        crate::tenant::ensure_room(&st, &user, r).await?;
    }
    let mut days = req.week_days.clone();
    days.sort();
    days.dedup();
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO groups (course_id, name, teacher_id, room_id, start_date, week_days, start_time, end_time,
                             total_lessons, capacity, created_by, manager_id, tenant_id, district)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13, NULLIF(btrim($14), '')) RETURNING id",
    )
    .bind(req.course_id)
    .bind(req.name.trim())
    .bind(req.teacher_id)
    .bind(req.room_id)
    .bind(req.start_date)
    .bind(&days)
    .bind(req.start_time)
    .bind(req.end_time)
    .bind(req.total_lessons.unwrap_or(course_lessons))
    .bind(req.capacity.unwrap_or(15))
    .bind(user.id)
    .bind(manager_id)
    .bind(tenant)
    .bind(clean_district(req.district.as_deref())?)
    .fetch_one(&st.db)
    .await?;
    audit::log(&st.db, user.id, "create", "group", id, json!({ "name": req.name, "manager_id": manager_id })).await;
    Ok(Json(fetch_group(&st, &user, id).await?))
}

#[derive(Debug, Deserialize)]
pub struct UpdateGroup {
    pub name: Option<String>,
    pub capacity: Option<i32>,
    pub is_open_for_enrollment: Option<bool>,
    /// Faqat `draft` holatida o'zgartirish mumkin bo'lgan maydonlar:
    pub teacher_id: Option<Uuid>,
    pub room_id: Option<Uuid>,
    pub start_date: Option<NaiveDate>,
    pub week_days: Option<Vec<i16>>,
    pub start_time: Option<NaiveTime>,
    pub end_time: Option<NaiveTime>,
    pub total_lessons: Option<i32>,
    pub status: Option<String>,
    /// Mas'ul menejerni almashtirish — faqat owner/admin
    pub manager_id: Option<Uuid>,
    /// Bo'sh matn — tumanni olib tashlaydi
    pub district: Option<String>,
}

/// Tuman nomi: ko'pi bilan 60 belgi (bo'sh — tuman yo'q)
fn clean_district(d: Option<&str>) -> AppResult<Option<String>> {
    let d = d.map(str::trim).filter(|x| !x.is_empty());
    if d.is_some_and(|x| x.chars().count() > 60) {
        return Err(AppError::bad("Tuman nomi 60 belgidan oshmasin"));
    }
    Ok(d.map(str::to_string))
}

#[cfg(test)]
mod district_tests {
    use super::clean_district;

    #[test]
    fn district_is_trimmed_and_limited() {
        assert_eq!(clean_district(Some("  Xonqa ")).unwrap().as_deref(), Some("Xonqa"));
        assert_eq!(clean_district(Some("   ")).unwrap(), None);
        assert_eq!(clean_district(None).unwrap(), None);
        assert!(clean_district(Some(&"x".repeat(61))).is_err());
    }
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateGroup>,
) -> AppResult<Json<GroupRow>> {
    user.require(STAFF)?;
    let district = match req.district.as_deref() {
        Some(d) => {
            clean_district(Some(d))?;
            Some(d.trim().to_string())
        }
        None => None,
    };
    let g = fetch_group(&st, &user, id).await?;
    let tenant: Option<Uuid> = sqlx::query_scalar("SELECT tenant_id FROM groups WHERE id = $1")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    let schedule_change = req.teacher_id.is_some()
        || req.start_date.is_some()
        || req.week_days.is_some()
        || req.start_time.is_some()
        || req.end_time.is_some()
        || req.total_lessons.is_some();
    if schedule_change && g.status != "draft" {
        return Err(AppError::Conflict(
            "Guruh boshlangan: jadvalni o'zgartirish uchun alohida darslarni ko'chiring yoki o'qituvchini dars bo'yicha almashtiring".into(),
        ));
    }
    if let Some(t) = req.teacher_id {
        ensure_teacher(&st, t, tenant).await?;
    }
    if let Some(r) = req.room_id {
        crate::tenant::ensure_room(&st, &user, r).await?;
    }
    if let Some(m) = req.manager_id
        && m != g.manager_id
    {
        user.require(&[Role::Owner, Role::Admin])?;
        ensure_manager(&st, m, tenant).await?;
    }
    if let Some(s) = &req.status
        && !["draft", "active", "finished", "cancelled"].contains(&s.as_str())
    {
        return Err(AppError::bad("Noto'g'ri status"));
    }
    sqlx::query(
        "UPDATE groups SET
            name = COALESCE($2, name), capacity = COALESCE($3, capacity),
            is_open_for_enrollment = COALESCE($4, is_open_for_enrollment),
            teacher_id = COALESCE($5, teacher_id), room_id = COALESCE($6, room_id),
            start_date = COALESCE($7, start_date), week_days = COALESCE($8, week_days),
            start_time = COALESCE($9, start_time), end_time = COALESCE($10, end_time),
            total_lessons = COALESCE($11, total_lessons), status = COALESCE($12, status),
            manager_id = COALESCE($13, manager_id),
            district = CASE WHEN $14::text IS NULL THEN district ELSE NULLIF(btrim($14), '') END
         WHERE id = $1",
    )
    .bind(id)
    .bind(req.name)
    .bind(req.capacity)
    .bind(req.is_open_for_enrollment)
    .bind(req.teacher_id)
    .bind(req.room_id)
    .bind(req.start_date)
    .bind(req.week_days)
    .bind(req.start_time)
    .bind(req.end_time)
    .bind(req.total_lessons)
    .bind(req.status)
    .bind(req.manager_id)
    .bind(district)
    .execute(&st.db)
    .await?;
    audit::log(&st.db, user.id, "update", "group", id, json!({ "manager_id": req.manager_id })).await;
    Ok(Json(fetch_group(&st, &user, id).await?))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct GroupStudent {
    pub student_id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub status: String,
    pub joined_at: NaiveDate,
    pub absences: i64,
}

pub async fn students(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<GroupStudent>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    crate::tenant::ensure_group(&st, &user, id).await?;
    if user.role == Role::Teacher {
        let g = fetch_group(&st, &user, id).await?;
        if g.teacher_id != user.id {
            return Err(AppError::Forbidden);
        }
    }
    let rows = sqlx::query_as(
        "SELECT e.student_id, p.full_name, p.phone, e.status, e.joined_at,
                (SELECT count(*) FROM attendance a JOIN lessons l ON l.id = a.lesson_id
                 WHERE l.group_id = e.group_id AND a.student_id = e.student_id AND a.status = 'absent') AS absences
         FROM enrollments e JOIN persons p ON p.id = e.student_id
         WHERE e.group_id = $1 ORDER BY p.full_name",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

pub async fn enroll_in_tx(tx: &mut sqlx::PgConnection, group_id: Uuid, student_id: Uuid) -> AppResult<()> {
    let (capacity, status): (i32, String) =
        sqlx::query_as("SELECT capacity, status FROM groups WHERE id = $1 FOR UPDATE")
            .bind(group_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::NotFound("Guruh"))?;
    if status == "finished" || status == "cancelled" {
        return Err(AppError::Conflict("Guruh yopilgan".into()));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM enrollments WHERE group_id = $1 AND status = 'active'")
        .bind(group_id)
        .fetch_one(&mut *tx)
        .await?;
    if count >= capacity as i64 {
        return Err(AppError::Conflict(format!("Guruh to'lgan ({capacity} o'rin)")));
    }
    sqlx::query(
        "INSERT INTO enrollments (group_id, student_id, joined_at) VALUES ($1, $2, CURRENT_DATE)
         ON CONFLICT (group_id, student_id) DO UPDATE SET status = 'active'",
    )
    .bind(group_id)
    .bind(student_id)
    .execute(&mut *tx)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct EnrollReq {
    pub student_ids: Vec<Uuid>,
}

pub async fn enroll(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<EnrollReq>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    crate::tenant::ensure_group(&st, &user, id).await?;
    // O'quvchilar guruh bilan bir tenant'dan bo'lishi shart
    for sid in &req.student_ids {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM persons p JOIN groups g ON g.id = $2
                            WHERE p.id = $1 AND p.role = 'student' AND p.deleted_at IS NULL
                              AND (g.tenant_id IS NULL OR p.tenant_id = g.tenant_id))",
        )
        .bind(sid)
        .bind(id)
        .fetch_one(&st.db)
        .await?;
        if !ok {
            return Err(AppError::NotFound("O'quvchi"));
        }
    }
    let mut tx = st.db.begin().await?;
    for sid in &req.student_ids {
        enroll_in_tx(&mut tx, id, *sid).await?;
    }
    audit::log(
        &mut *tx,
        user.id,
        "enroll",
        "group",
        id,
        json!({ "students": req.student_ids }),
    )
    .await;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "count": req.student_ids.len() })))
}

pub async fn unenroll(
    user: AuthUser,
    State(st): State<AppState>,
    Path((id, student_id)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    crate::tenant::ensure_group(&st, &user, id).await?;
    // Chiqishdan oldin boshlangan davr hisobi yozib qo'yiladi (fon vazifasi kechiksa ham yo'qolmasin)
    crate::modules::payments::accrue(&st.db, st.today(), Some(student_id)).await?;
    sqlx::query("UPDATE enrollments SET status = 'left' WHERE group_id = $1 AND student_id = $2")
        .bind(id)
        .bind(student_id)
        .execute(&st.db)
        .await?;
    audit::log(
        &st.db,
        user.id,
        "unenroll",
        "group",
        id,
        json!({ "student": student_id }),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
struct Conflict {
    date: NaiveDate,
    group_name: String,
    reason: String,
}

/// Guruhga start berish: darslarni yaratadi va guruhni `active` qiladi.
pub async fn start(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    let g = fetch_group(&st, &user, id).await?;
    if g.status != "draft" {
        return Err(AppError::Conflict("Guruh allaqachon boshlangan".into()));
    }
    let holidays: HashSet<NaiveDate> = sqlx::query_scalar("SELECT date FROM holidays WHERE date >= $1")
        .bind(g.start_date)
        .fetch_all(&st.db)
        .await?
        .into_iter()
        .collect();
    let dates = generate_lesson_dates(g.start_date, &g.week_days, g.total_lessons as usize, &holidays)
        .map_err(|e| AppError::bad(e.to_string()))?;

    let mut tx = st.db.begin().await?;

    // O'qituvchi yoki xona shu vaqtda boshqa guruhda bandmi?
    let conflicts: Vec<Conflict> = sqlx::query_as(
        "SELECT l.date, g.name AS group_name,
                CASE WHEN l.teacher_id = $2 THEN 'o''qituvchi band' ELSE 'xona band' END AS reason
         FROM lessons l JOIN groups g ON g.id = l.group_id
         WHERE l.date = ANY($1) AND l.status <> 'cancelled' AND l.group_id <> $5
           AND (l.teacher_id = $2 OR ($3::uuid IS NOT NULL AND l.room_id = $3))
           AND l.start_time < $6 AND l.end_time > $4
         ORDER BY l.date LIMIT 20",
    )
    .bind(&dates)
    .bind(g.teacher_id)
    .bind(g.room_id)
    .bind(g.start_time)
    .bind(id)
    .bind(g.end_time)
    .fetch_all(&mut *tx)
    .await?;
    if !conflicts.is_empty() {
        let list: Vec<String> = conflicts
            .iter()
            .map(|c| format!("{} — {} ({})", c.date, c.group_name, c.reason))
            .collect();
        return Err(AppError::Conflict(format!("Jadval to'qnashuvi: {}", list.join("; "))));
    }

    let nums: Vec<i32> = (1..=dates.len() as i32).collect();
    sqlx::query(
        "INSERT INTO lessons (group_id, lesson_no, date, start_time, end_time, teacher_id, room_id)
         SELECT $1, n, d, $4, $5, $6, $7 FROM UNNEST($2::int[], $3::date[]) AS t(n, d)",
    )
    .bind(id)
    .bind(&nums)
    .bind(&dates)
    .bind(g.start_time)
    .bind(g.end_time)
    .bind(g.teacher_id)
    .bind(g.room_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE groups SET status = 'active' WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    audit::log(
        &mut *tx,
        user.id,
        "start",
        "group",
        id,
        json!({ "lessons": dates.len() }),
    )
    .await;
    tx.commit().await?;

    Ok(Json(json!({
        "ok": true,
        "lessons_created": dates.len(),
        "first_lesson": dates.first(),
        "last_lesson": dates.last(),
    })))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct LessonRow {
    pub id: Uuid,
    pub lesson_no: i32,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub teacher_id: Uuid,
    pub status: String,
    pub present: i64,
    pub absent: i64,
    pub marked: bool,
}

pub async fn lessons(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<LessonRow>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    crate::tenant::ensure_group(&st, &user, id).await?;
    if user.role == Role::Teacher {
        let g = fetch_group(&st, &user, id).await?;
        if g.teacher_id != user.id {
            return Err(AppError::Forbidden);
        }
    }
    let rows = sqlx::query_as(
        "SELECT l.id, l.lesson_no, l.date, l.start_time, l.end_time, l.teacher_id, l.status,
                count(*) FILTER (WHERE a.status IN ('present','late')) AS present,
                count(*) FILTER (WHERE a.status = 'absent') AS absent,
                count(a.student_id) > 0 AS marked
         FROM lessons l LEFT JOIN attendance a ON a.lesson_id = l.id
         WHERE l.group_id = $1 GROUP BY l.id ORDER BY l.lesson_no",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[cfg(test)]
mod tests {
    use axum::{Json, extract::{Path, Query, State}};
    use chrono::NaiveDate;
    use serde_json::json;

    use super::*;
    use crate::{
        modules::students,
        state::AppState,
        test_support::{self as ts, person_in},
    };

    /// O'qituvchi va o'quvchi guruhsiz, alohida yaratiladi; biriktirish keyin, alohida — bittasi bir nechta guruhga
    #[sqlx::test(migrations = "../../migrations")]
    async fn teachers_and_students_exist_alone_and_attach_to_many_groups(db: sqlx::PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let manager = person_in(&db, Role::Manager, "men1", Some(admin.id)).await;
        let teacher = person_in(&db, Role::Teacher, "teach1", Some(admin.id)).await;
        let other_teacher = person_in(&db, Role::Teacher, "teach2", Some(admin.id)).await;

        // O'quvchi yaratiladi: hech qanday guruhsiz (group_id yuborilsa ham e'tiborga olinmaydi)
        let mk = |name: &str, phone: &str| -> students::CreateStudent {
            serde_json::from_value(json!({ "full_name": name, "phone": phone, "group_id": Uuid::new_v4() })).unwrap()
        };
        let s1 = students::create(manager.clone(), State(st.clone()), Json(mk("Aziz", "+998901110001"))).await.unwrap().0;
        let s2 = students::create(manager.clone(), State(st.clone()), Json(mk("Bobur", "+998901110002"))).await.unwrap().0;
        assert!(s1.groups.is_empty() && s2.groups.is_empty(), "yaratish guruhga bog'lanmaydi");

        // Bitta o'qituvchi 3 ta turli kursda (guruhda) dars beradi
        let mut groups = vec![];
        for day in [11, 12, 13] {
            let course = ts::course_in(&db, admin.id).await;
            groups.push(ts::group(&db, course, teacher.id, manager.id, "draft", NaiveDate::from_ymd_opt(2027, 1, day).unwrap(), 10).await);
        }
        // Bitta o'quvchi hammasiga, ikkinchisi faqat bittasiga biriktiriladi
        for g in &groups {
            let _ = enroll(manager.clone(), State(st.clone()), Path(*g), Json(EnrollReq { student_ids: vec![s1.person.id] })).await.unwrap();
        }
        let _ = enroll(manager.clone(), State(st.clone()), Path(groups[0]), Json(EnrollReq { student_ids: vec![s2.person.id] })).await.unwrap();

        let of = |t: Uuid| Query(ListQuery { teacher_id: Some(t) });
        let mine = list(admin.clone(), State(st.clone()), of(teacher.id)).await.unwrap().0;
        assert_eq!(mine.len(), 3, "bir o'qituvchi — 3 ta guruh");
        assert!(mine.iter().all(|g| g.teacher_id == teacher.id));
        assert!(list(admin.clone(), State(st.clone()), of(other_teacher.id)).await.unwrap().0.is_empty());
        assert_eq!(list(admin.clone(), State(st.clone()), Query(ListQuery { teacher_id: None })).await.unwrap().0.len(), 3);

        let d1 = students::get_one(manager.clone(), State(st.clone()), Path(s1.person.id)).await.unwrap().0;
        let d2 = students::get_one(manager.clone(), State(st.clone()), Path(s2.person.id)).await.unwrap().0;
        assert_eq!((d1.groups.len(), d2.groups.len()), (3, 1));

        // O'qituvchi o'z guruhlarinigina ko'radi (filtr bilan chetlab o'tib bo'lmaydi)
        let own = list(teacher.clone(), State(st.clone()), of(other_teacher.id)).await.unwrap().0;
        assert_eq!(own.len(), 3);
    }
}
