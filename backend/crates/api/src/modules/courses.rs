use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::{AuthUser, Role, STAFF},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

pub const COURSE_COLS: &str =
    "id, slug, name, short_desc, description, level, price, total_lessons, image_url, is_published, study_language, created_at";

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Course {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_desc: String,
    pub description: String,
    pub level: String,
    pub price: i64,
    pub total_lessons: i32,
    pub image_url: Option<String>,
    pub is_published: bool,
    /// en | ru | tr | ko; til kursi bo'lmasa — yo'q
    pub study_language: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow, Clone)]
pub struct CourseModule {
    #[serde(default)]
    pub position: i32,
    pub title: String,
    #[serde(default)]
    pub topics: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct CourseDetail {
    #[serde(flatten)]
    pub course: Course,
    pub modules: Vec<CourseModule>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct CourseInput {
    #[validate(length(min = 2))]
    pub name: String,
    /// Bo'sh bo'lsa nomdan yasaladi
    pub slug: Option<String>,
    #[serde(default)]
    pub short_desc: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "beginner")]
    pub level: String,
    #[validate(range(min = 0))]
    pub price: i64,
    #[validate(range(min = 1, max = 1000))]
    pub total_lessons: i32,
    pub image_url: Option<String>,
    #[serde(default)]
    pub is_published: bool,
    #[serde(default)]
    pub study_language: Option<String>,
    #[serde(default)]
    pub modules: Vec<CourseModule>,
}
fn beginner() -> String {
    "beginner".into()
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let mapped = match c {
            'a'..='z' | '0'..='9' => Some(c),
            'ʻ' | '\'' | 'ʼ' | '`' | '‘' | '’' => None,
            _ => Some('-'),
        };
        if let Some(m) = mapped
            && !(m == '-' && (out.is_empty() || out.ends_with('-')))
        {
            out.push(m);
        }
    }
    out.trim_end_matches('-').to_string()
}

pub async fn load_modules(db: &sqlx::PgPool, course_id: Uuid) -> AppResult<Vec<CourseModule>> {
    Ok(
        sqlx::query_as("SELECT position, title, topics FROM course_modules WHERE course_id = $1 ORDER BY position")
            .bind(course_id)
            .fetch_all(db)
            .await?,
    )
}

async fn save_modules(tx: &mut sqlx::PgConnection, course_id: Uuid, modules: &[CourseModule]) -> AppResult<()> {
    sqlx::query("DELETE FROM course_modules WHERE course_id = $1")
        .bind(course_id)
        .execute(&mut *tx)
        .await?;
    for (i, m) in modules.iter().enumerate() {
        sqlx::query("INSERT INTO course_modules (course_id, position, title, topics) VALUES ($1,$2,$3,$4)")
            .bind(course_id)
            .bind(i as i32 + 1)
            .bind(&m.title)
            .bind(&m.topics)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

fn check_level(l: &str) -> AppResult<()> {
    if ["beginner", "intermediate", "advanced"].contains(&l) {
        Ok(())
    } else {
        Err(AppError::bad("level: beginner | intermediate | advanced"))
    }
}

fn check_study_language(l: Option<&str>) -> AppResult<()> {
    match l {
        Some(l) if !crate::domain::audio::STUDY_LANGS.iter().any(|(c, _)| *c == l) => {
            Err(AppError::bad("O'rgatiladigan til ro'yxatda yo'q"))
        }
        _ => Ok(()),
    }
}

pub async fn list(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<Course>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let rows = sqlx::query_as(&format!(
        "SELECT {COURSE_COLS} FROM courses WHERE ($1::uuid IS NULL OR tenant_id = $1) ORDER BY created_at DESC"
    ))
    .bind(user.scope())
    .fetch_all(&st.db)
        .await?;
    Ok(Json(rows))
}

pub async fn get_one(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<CourseDetail>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    let course: Course = sqlx::query_as(&format!(
        "SELECT {COURSE_COLS} FROM courses WHERE id = $1 AND ($2::uuid IS NULL OR tenant_id = $2)"
    ))
        .bind(id)
        .bind(user.scope())
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Kurs"))?;
    let modules = load_modules(&st.db, id).await?;
    Ok(Json(CourseDetail { course, modules }))
}

pub async fn create(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CourseInput>,
) -> AppResult<Json<CourseDetail>> {
    user.require(STAFF)?;
    req.validate()?;
    check_level(&req.level)?;
    check_study_language(req.study_language.as_deref())?;
    let slug = slugify(req.slug.as_deref().filter(|s| !s.is_empty()).unwrap_or(&req.name));
    let mut tx = st.db.begin().await?;
    let course: Course = sqlx::query_as(&format!(
        "INSERT INTO courses (slug, name, short_desc, description, level, price, total_lessons, image_url, is_published, tenant_id, study_language)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING {COURSE_COLS}"
    ))
    .bind(&slug)
    .bind(&req.name)
    .bind(&req.short_desc)
    .bind(&req.description)
    .bind(&req.level)
    .bind(req.price)
    .bind(req.total_lessons)
    .bind(&req.image_url)
    .bind(req.is_published)
    .bind(user.scope())
    .bind(&req.study_language)
    .fetch_one(&mut *tx)
    .await?;
    save_modules(&mut tx, course.id, &req.modules).await?;
    audit::log(
        &mut *tx,
        user.id,
        "create",
        "course",
        course.id,
        json!({ "name": course.name }),
    )
    .await;
    tx.commit().await?;
    let modules = load_modules(&st.db, course.id).await?;
    Ok(Json(CourseDetail { course, modules }))
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<CourseInput>,
) -> AppResult<Json<CourseDetail>> {
    user.require(STAFF)?;
    req.validate()?;
    check_level(&req.level)?;
    check_study_language(req.study_language.as_deref())?;
    let slug = slugify(req.slug.as_deref().filter(|s| !s.is_empty()).unwrap_or(&req.name));
    crate::tenant::ensure_course(&st, &user, id).await?;
    let mut tx = st.db.begin().await?;
    let course: Course = sqlx::query_as(&format!(
        "UPDATE courses SET slug=$2, name=$3, short_desc=$4, description=$5, level=$6, price=$7, total_lessons=$8,
                image_url=$9, is_published=$10, study_language=$11 WHERE id=$1 RETURNING {COURSE_COLS}"
    ))
    .bind(id)
    .bind(&slug)
    .bind(&req.name)
    .bind(&req.short_desc)
    .bind(&req.description)
    .bind(&req.level)
    .bind(req.price)
    .bind(req.total_lessons)
    .bind(&req.image_url)
    .bind(req.is_published)
    .bind(&req.study_language)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound("Kurs"))?;
    save_modules(&mut tx, id, &req.modules).await?;
    audit::log(&mut *tx, user.id, "update", "course", id, json!({})).await;
    tx.commit().await?;
    let modules = load_modules(&st.db, id).await?;
    Ok(Json(CourseDetail { course, modules }))
}

pub async fn remove(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    crate::tenant::ensure_course(&st, &user, id).await?;
    let has_groups: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM groups WHERE course_id = $1)")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    if has_groups {
        return Err(AppError::Conflict(
            "Kursda guruhlar bor — o'chirish o'rniga nashrdan olib tashlang".into(),
        ));
    }
    sqlx::query("DELETE FROM courses WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn slugs() {
        assert_eq!(slugify("Frontend (React)"), "frontend-react");
        assert_eq!(slugify("Kompyuter savodxonligi"), "kompyuter-savodxonligi");
        assert_eq!(slugify("Ingliz tili o'rta"), "ingliz-tili-orta");
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::test_support as ts;

    #[sqlx::test(migrations = "../../migrations")]
    async fn study_language_is_saved_and_validated(db: sqlx::PgPool) {
        let admin = ts::person(&db, Role::Admin, "adm1").await;
        let st = State(AppState::for_test_with(db, crate::config::Config::for_test()));
        let input = |lang: &str| -> CourseInput {
            serde_json::from_value(json!({ "name": "Turk tili", "price": 0, "total_lessons": 10, "study_language": lang })).unwrap()
        };
        let user = || admin.clone();
        let Json(c) = create(user(), st.clone(), Json(input("tr"))).await.unwrap();
        assert_eq!(c.course.study_language.as_deref(), Some("tr"));
        let Json(c) = update(user(), st.clone(), Path(c.course.id), Json(input("ko"))).await.unwrap();
        assert_eq!(c.course.study_language.as_deref(), Some("ko"));
        assert!(create(user(), st, Json(input("fr"))).await.is_err());
    }
}
