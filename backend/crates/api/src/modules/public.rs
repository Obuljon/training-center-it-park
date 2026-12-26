//! Landing sahifa uchun ommaviy API. Bu yerda HECH QACHON o'quvchi ro'yxati, telefonlar
//! va boshqa ichki ma'lumotlar qaytarilmaydi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
    error::{AppError, AppResult},
    modules::{
        courses::{CourseModule, load_modules},
        persons::normalize_phone,
    },
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PublicCourse {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_desc: String,
    pub level: String,
    pub price: i64,
    pub total_lessons: i32,
    pub image_url: Option<String>,
    pub next_start: Option<NaiveDate>,
}

pub async fn courses(State(st): State<AppState>) -> AppResult<Json<Vec<PublicCourse>>> {
    let rows = sqlx::query_as(
        "SELECT c.id, c.slug, c.name, c.short_desc, c.level, c.price, c.total_lessons, c.image_url,
                (SELECT min(g.start_date) FROM groups g WHERE g.course_id = c.id AND g.is_open_for_enrollment
                   AND g.status IN ('draft','active') AND g.start_date >= CURRENT_DATE) AS next_start
         FROM courses c WHERE c.is_published ORDER BY c.name",
    )
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PublicGroup {
    pub id: Uuid,
    pub name: String,
    pub district: Option<String>,
    pub start_date: NaiveDate,
    pub week_days: Vec<i16>,
    pub start_time: NaiveTime,
    pub end_time: NaiveTime,
    pub teacher_name: String,
    pub seats_left: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PublicCourseFull {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_desc: String,
    pub description: String,
    pub level: String,
    pub price: i64,
    pub total_lessons: i32,
    pub image_url: Option<String>,
}

pub async fn course_detail(State(st): State<AppState>, Path(slug): Path<String>) -> AppResult<Json<serde_json::Value>> {
    let c: PublicCourseFull = sqlx::query_as(
        "SELECT id, slug, name, short_desc, description, level, price, total_lessons, image_url
         FROM courses WHERE slug = $1 AND is_published",
    )
    .bind(&slug)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound("Kurs"))?;
    let modules: Vec<CourseModule> = load_modules(&st.db, c.id).await?;
    let groups: Vec<PublicGroup> = sqlx::query_as(
        "SELECT g.id, g.name, g.district, g.start_date, g.week_days, g.start_time, g.end_time, t.full_name AS teacher_name,
                GREATEST(g.capacity - (SELECT count(*) FROM enrollments e WHERE e.group_id = g.id AND e.status='active'), 0) AS seats_left
         FROM groups g JOIN persons t ON t.id = g.teacher_id
         WHERE g.course_id = $1 AND g.is_open_for_enrollment AND g.status IN ('draft','active')
           AND g.start_date >= CURRENT_DATE - 14
         ORDER BY g.start_date",
    )
    .bind(c.id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!({ "course": c, "modules": modules, "groups": groups })))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PublicTeacher {
    pub id: Uuid,
    pub full_name: String,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
}

pub async fn teachers(State(st): State<AppState>) -> AppResult<Json<Vec<PublicTeacher>>> {
    Ok(Json(
        sqlx::query_as(
            "SELECT id, full_name, photo_url, bio FROM persons
             WHERE role='teacher' AND show_on_landing AND status='active' AND deleted_at IS NULL ORDER BY full_name",
        )
        .fetch_all(&st.db)
        .await?,
    ))
}

/// Markaz nomi va kontaktlari (`CENTER_*` env). Faqat markazning o'z ma'lumoti.
pub async fn info(State(st): State<AppState>) -> Json<serde_json::Value> {
    let lang = crate::i18n::current();
    let c = &st.cfg.contacts;
    Json(json!({
        "name": st.cfg.center_name(lang),
        "address": c.address(lang),
        "phone": c.phone,
        "email": c.email,
        "telegram": c.telegram,
        "instagram": c.instagram,
        "map_url": c.map_url,
    }))
}

/// Umumiy sonlar (agregat — shaxsiy ma'lumot yo'q)
pub async fn stats(State(st): State<AppState>) -> AppResult<Json<serde_json::Value>> {
    let (courses, active_groups, open_groups, teachers): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM courses WHERE is_published),
                (SELECT count(*) FROM groups WHERE status = 'active'),
                (SELECT count(*) FROM groups WHERE is_open_for_enrollment AND status IN ('draft','active')
                   AND start_date >= CURRENT_DATE),
                (SELECT count(*) FROM persons WHERE role = 'teacher' AND status = 'active' AND deleted_at IS NULL)",
    )
    .fetch_one(&st.db)
    .await?;
    Ok(Json(json!({
        "courses": courses, "active_groups": active_groups, "open_groups": open_groups, "teachers": teachers,
    })))
}

/// Yaqin boshlanadigan ochiq guruhlar (barcha kurslar bo'yicha)
pub async fn upcoming_groups(State(st): State<AppState>) -> AppResult<Json<Vec<crate::modules::chat::GroupInfoRow>>> {
    Ok(Json(
        sqlx::query_as(crate::modules::chat::UPCOMING_GROUPS_SQL)
            .bind(12_i64)
            .fetch_all(&st.db)
            .await?,
    ))
}

#[derive(Debug, Deserialize, Validate)]
pub struct LeadReq {
    #[validate(length(min = 2, max = 100))]
    pub full_name: String,
    #[validate(length(min = 9, max = 20))]
    pub phone: String,
    pub course_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
    /// Honeypot: odam to'ldirmaydigan yashirin maydon. To'ldirilgan bo'lsa — bot.
    #[serde(default)]
    pub website: String,
    pub captcha_id: Option<Uuid>,
    pub captcha: Option<String>,
    /// `landing` (default) yoki `chatbot`
    pub source: Option<String>,
    /// Chat ichidan yuborilgan bo'lsa — suhbatni ariza bilan bog'lash uchun
    pub chat_session_id: Option<Uuid>,
}

pub async fn create_lead(State(st): State<AppState>, Json(r): Json<LeadReq>) -> AppResult<Json<serde_json::Value>> {
    if !r.website.is_empty() {
        return Ok(Json(json!({ "ok": true })));
    }
    r.validate()?;
    let source = r.source.as_deref().unwrap_or("landing");
    if !["landing", "chatbot"].contains(&source) {
        return Err(AppError::bad("Noto'g'ri ariza manbasi"));
    }
    crate::modules::captcha::verify(&st, r.captcha_id, r.captcha.as_deref()).await?;
    let phone = normalize_phone(&r.phone);
    // Oddiy spam himoyasi: bitta raqamdan 10 daqiqada 3 tadan ko'p ariza yo'q
    let recent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM leads WHERE phone = $1 AND created_at > now() - interval '10 minutes'",
    )
    .bind(&phone)
    .fetch_one(&st.db)
    .await?;
    if recent >= 3 {
        return Err(AppError::Conflict(
            "Arizangiz qabul qilingan, tez orada bog'lanamiz".into(),
        ));
    }
    let lead_id: Uuid = sqlx::query_scalar(
        // Landing keshi eski bo'lishi mumkin (kurs/guruh o'chirilgan) — ariza baribir saqlanadi, havola esa bo'sh qoladi
        "INSERT INTO leads (full_name, phone, course_id, group_id, source)
         VALUES ($1, $2, (SELECT id FROM courses WHERE id = $3), (SELECT id FROM groups WHERE id = $4), $5)
         RETURNING id",
    )
    .bind(r.full_name.trim())
    .bind(phone)
    .bind(r.course_id)
    .bind(r.group_id)
    .bind(source)
    .fetch_one(&st.db)
    .await?;
    if source == "chatbot"
        && let Some(sid) = r.chat_session_id
    {
        sqlx::query("UPDATE chat_sessions SET lead_id = $2 WHERE id = $1 AND lead_id IS NULL")
            .bind(sid)
            .bind(lead_id)
            .execute(&st.db)
            .await?;
    }
    Ok(Json(
        json!({ "ok": true, "message": crate::i18n::t("Rahmat! Menejerimiz tez orada siz bilan bog'lanadi.") }),
    ))
}
