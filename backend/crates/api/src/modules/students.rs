//! O'quvchilar va "Ota-ona nazorati".
//!
//! O'quvchi qo'shilganda unga bir yoki bir nechta ota-ona (telefon + Telegram username) biriktiriladi.
//! O'quvchi darsga kelmasa, shu kontaktlarga notifier orqali matn + ovozli xabar boradi.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::{AuthUser, Role, STAFF},
    error::{AppError, AppResult},
    i18n::Lang,
    modules::{
        audit,
        persons::{CreatePerson, PERSON_COLS, Person, insert_person, normalize_phone},
    },
    state::AppState,
};
use crate::modules::persons::{generate_login, temporary_password};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ParentContact {
    pub id: Uuid,
    pub student_id: Uuid,
    pub full_name: String,
    pub relation: String,
    pub phone: String,
    pub telegram_username: Option<String>,
    pub telegram_user_id: Option<i64>,
    pub notify_text: bool,
    pub notify_voice: bool,
    /// Xabar tili (matn va ovoz): uz | ru | en
    pub language: Lang,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

const PARENT_COLS: &str = "id, student_id, full_name, relation, phone, telegram_username, telegram_user_id, \
                           notify_text, notify_voice, language, is_active, created_at";

#[derive(Debug, Deserialize, Validate, Clone)]
pub struct ParentInput {
    #[validate(length(min = 2, message = "Ota-ona ismi kamida 2 harf"))]
    pub full_name: String,
    #[serde(default = "default_relation")]
    pub relation: String,
    #[validate(length(min = 9, message = "Telefon raqam noto'g'ri"))]
    pub phone: String,
    pub telegram_username: Option<String>,
    #[serde(default = "yes")]
    pub notify_text: bool,
    #[serde(default = "yes")]
    pub notify_voice: bool,
    #[serde(default)]
    pub language: Lang,
}
fn default_relation() -> String {
    "parent".into()
}
fn yes() -> bool {
    true
}

/// "@Aziz_Karimov" yoki "https://t.me/aziz_karimov" → "aziz_karimov"
pub fn normalize_username(u: &str) -> Option<String> {
    let u = u.trim();
    let u = u.rsplit('/').next().unwrap_or(u).trim_start_matches('@').trim();
    if u.is_empty() { None } else { Some(u.to_lowercase()) }
}

fn validate_parent(p: &ParentInput) -> AppResult<()> {
    p.validate()?;
    if !["father", "mother", "guardian", "parent"].contains(&p.relation.as_str()) {
        return Err(AppError::bad("relation: father | mother | guardian | parent"));
    }
    if let Some(u) = p.telegram_username.as_deref().and_then(normalize_username) {
        let ok = u.len() >= 5 && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok {
            return Err(AppError::bad(format!("Telegram username noto'g'ri: {u}")));
        }
    }
    Ok(())
}

async fn insert_parents(
    tx: &mut sqlx::PgConnection,
    student_id: Uuid,
    parents: &[ParentInput],
) -> AppResult<Vec<ParentContact>> {
    let mut out = Vec::with_capacity(parents.len());
    for p in parents {
        let row: ParentContact = sqlx::query_as(&format!(
            "INSERT INTO parent_contacts (student_id, full_name, relation, phone, telegram_username, notify_text, notify_voice, language)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING {PARENT_COLS}"
        ))
        .bind(student_id)
        .bind(p.full_name.trim())
        .bind(&p.relation)
        .bind(normalize_phone(&p.phone))
        .bind(p.telegram_username.as_deref().and_then(normalize_username))
        .bind(p.notify_text)
        .bind(p.notify_voice)
        .bind(p.language)
        .fetch_one(&mut *tx)
        .await?;
        out.push(row);
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct StudentDetail {
    #[serde(flatten)]
    pub person: Person,
    pub parents: Vec<ParentContact>,
    pub groups: Vec<StudentGroup>,
    /// Faqat yaratish javobida: o'quvchiga beriladigan login va vaqtinchalik parol (boshqa hech qachon ko'rsatilmaydi)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credentials: Option<Credentials>,
}

#[derive(Debug, Serialize)]
pub struct Credentials {
    pub login: String,
    pub password: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct StudentGroup {
    pub group_id: Uuid,
    pub group_name: String,
    pub course_name: String,
    pub enrollment_status: String,
    pub joined_at: NaiveDate,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct StudentRow {
    pub id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub parents_count: i64,
    pub telegram_linked: bool,
    pub groups: Vec<String>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub q: Option<String>,
    pub group_id: Option<Uuid>,
}

pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<StudentRow>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    // O'qituvchi faqat o'z guruhlaridagi o'quvchilarni ko'radi
    let teacher_filter = (user.role == Role::Teacher).then_some(user.id);
    let rows: Vec<StudentRow> = sqlx::query_as(
        "SELECT p.id, p.full_name, p.phone, p.status, p.created_at,
                (SELECT count(*) FROM parent_contacts pc WHERE pc.student_id = p.id AND pc.is_active) AS parents_count,
                EXISTS (SELECT 1 FROM parent_contacts pc WHERE pc.student_id = p.id AND pc.is_active
                        AND pc.telegram_username IS NOT NULL) AS telegram_linked,
                COALESCE(ARRAY(SELECT g.name FROM enrollments e JOIN groups g ON g.id = e.group_id
                               WHERE e.student_id = p.id AND e.status = 'active'), '{}') AS groups
         FROM persons p
         WHERE p.role = 'student' AND p.deleted_at IS NULL AND ($4::uuid IS NULL OR p.tenant_id = $4)
           AND ($1::text IS NULL OR p.full_name ILIKE '%' || $1 || '%' OR p.phone ILIKE '%' || $1 || '%')
           AND ($2::uuid IS NULL OR EXISTS (SELECT 1 FROM enrollments e WHERE e.student_id = p.id AND e.group_id = $2))
           AND ($3::uuid IS NULL OR EXISTS (SELECT 1 FROM enrollments e JOIN groups g ON g.id = e.group_id
                                            WHERE e.student_id = p.id AND g.teacher_id = $3))
         ORDER BY p.created_at DESC LIMIT 1000",
    )
    .bind(q.q.filter(|s| !s.trim().is_empty()))
    .bind(q.group_id)
    .bind(teacher_filter)
    .bind(user.scope())
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct CreateStudent {
    pub full_name: String,
    pub phone: Option<String>,
    pub birth_date: Option<NaiveDate>,
    /// Ixtiyoriy: o'quvchi paneldagi o'z kabinetiga kirishi uchun login (yoki telefon) va vaqtinchalik parol.
    /// Parol berilsa — birinchi kirishda o'quvchi uni almashtiradi.
    pub username: Option<String>,
    pub password: Option<String>,
    /// Ota-ona nazorati bo'limi
    #[serde(default)]
    pub parents: Vec<ParentInput>,
}

pub async fn create(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CreateStudent>,
) -> AppResult<Json<StudentDetail>> {
    user.require(STAFF)?;
    for p in &req.parents {
        validate_parent(p)?;
    }
    // Har o'quvchiga kirish ma'lumoti: berilmagan login/parol avtomatik yaratiladi
    let login = req.username.as_deref().map(|u| u.trim().to_lowercase()).filter(|u| !u.is_empty());
    if let Some(l) = &login {
        crate::modules::auth::validate_login(l)?;
    }
    let pass = req.password.clone().filter(|p| !p.is_empty()).unwrap_or_else(temporary_password);
    crate::modules::auth::validate_password(&pass, login.as_deref())?;
    let mut person_req = CreatePerson {
        username: login,
        password: Some(pass.clone()),
        birth_date: req.birth_date,
        ..CreatePerson::basic(req.full_name, req.phone, Role::Student)
    };
    person_req.validate()?;

    // O'quvchi guruhsiz, alohida yaratiladi; guruhga biriktirish — alohida qadam (POST /groups/{id}/students)
    let mut tx = st.db.begin().await?;
    if person_req.username.is_none() {
        person_req.username = Some(generate_login(&mut tx, &person_req.full_name).await?);
    }
    let person = insert_person(&mut tx, &user, &person_req).await?;
    let parents = insert_parents(&mut tx, person.id, &req.parents).await?;
    tx.commit().await?;
    let groups = load_groups(&st, person.id).await?;
    let credentials = Some(Credentials { login: person.username.clone().unwrap_or_default(), password: pass });
    Ok(Json(StudentDetail { person, parents, groups, credentials }))
}

async fn load_groups(st: &AppState, id: Uuid) -> AppResult<Vec<StudentGroup>> {
    Ok(sqlx::query_as(
        "SELECT g.id AS group_id, g.name AS group_name, c.name AS course_name, e.status AS enrollment_status, e.joined_at
         FROM enrollments e JOIN groups g ON g.id = e.group_id JOIN courses c ON c.id = g.course_id
         WHERE e.student_id = $1 ORDER BY e.joined_at DESC",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?)
}

pub async fn get_one(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<StudentDetail>> {
    if user.id != id {
        user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    }
    let person: Person = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE id = $1 AND role = 'student' AND deleted_at IS NULL
         AND ($2::uuid IS NULL OR tenant_id = $2)"
    ))
    .bind(id)
    .bind(user.scope())
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound("O'quvchi"))?;
    let parents: Vec<ParentContact> = sqlx::query_as(&format!(
        "SELECT {PARENT_COLS} FROM parent_contacts WHERE student_id = $1 ORDER BY created_at"
    ))
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let groups = load_groups(&st, id).await?;
    Ok(Json(StudentDetail {
        person,
        parents,
        groups,
        credentials: None,
    }))
}

/// Ota-ona ro'yxatini to'liq almashtiradi (forma "saqlash" bosilganda)
pub async fn replace_parents(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(parents): Json<Vec<ParentInput>>,
) -> AppResult<Json<Vec<ParentContact>>> {
    user.require(STAFF)?;
    for p in &parents {
        validate_parent(p)?;
    }
    let mut tx = st.db.begin().await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM persons WHERE id=$1 AND role='student' AND deleted_at IS NULL
                        AND ($2::uuid IS NULL OR tenant_id = $2))",
    )
    .bind(id)
    .bind(user.scope())
    .fetch_one(&mut *tx)
    .await?;
    if !exists {
        return Err(AppError::NotFound("O'quvchi"));
    }
    // Eski kontaktlar o'chiriladi (ularga bog'liq yuborilmagan xabarlar ham CASCADE bilan ketadi)
    sqlx::query("DELETE FROM parent_contacts WHERE student_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let out = insert_parents(&mut tx, id, &parents).await?;
    audit::log(
        &mut *tx,
        user.id,
        "replace_parents",
        "student",
        id,
        json!({ "count": out.len() }),
    )
    .await;
    tx.commit().await?;
    Ok(Json(out))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct AttendanceHistoryRow {
    pub lesson_id: Uuid,
    pub date: NaiveDate,
    pub start_time: NaiveTime,
    pub group_name: String,
    pub status: Option<String>,
}

pub async fn attendance_history(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Vec<AttendanceHistoryRow>>> {
    if user.id != id {
        user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
        crate::tenant::ensure_person(&st, &user, id).await?;
    }
    let rows = sqlx::query_as(
        "SELECT l.id AS lesson_id, l.date, l.start_time, g.name AS group_name, a.status
         FROM enrollments e
         JOIN lessons l ON l.group_id = e.group_id AND l.date >= e.joined_at AND l.date <= CURRENT_DATE
         JOIN groups g ON g.id = l.group_id
         LEFT JOIN attendance a ON a.lesson_id = l.id AND a.student_id = e.student_id
         WHERE e.student_id = $1 AND l.status <> 'cancelled'
         ORDER BY l.date DESC LIMIT 200",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[cfg(test)]
mod tests {
    use super::normalize_username;

    #[test]
    fn usernames() {
        assert_eq!(normalize_username("@Aziz_Karimov").as_deref(), Some("aziz_karimov"));
        assert_eq!(
            normalize_username("https://t.me/aziz_karimov").as_deref(),
            Some("aziz_karimov")
        );
        assert_eq!(normalize_username("  "), None);
    }
}

/// O'quvchiga kirish ma'lumoti berish: login + vaqtinchalik parol (birinchi kirishda almashtiriladi)
#[cfg(test)]
mod db_tests {
    use axum::extract::{Json, State};
    use sqlx::PgPool;

    use super::*;
    use crate::{auth::Role, test_support as ts};

    fn req(name: &str, phone: Option<&str>, username: Option<&str>, password: Option<&str>) -> CreateStudent {
        CreateStudent {
            full_name: name.into(),
            phone: phone.map(Into::into),
            birth_date: None,
            username: username.map(Into::into),
            password: password.map(Into::into),
            parents: vec![],
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn student_gets_login_and_must_change_password(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let admin = ts::person(&db, Role::Admin, "adm").await;

        // Hech narsa berilmasa — login va parol avtomatik yaratiladi va bir marta qaytadi
        let plain = create(admin.clone(), State(st.clone()), Json(req("Oddiy Oquvchi", None, None, None))).await.unwrap();
        let c = plain.0.credentials.as_ref().unwrap();
        assert_eq!(c.login, "oddiy.oquvchi");
        assert!(plain.0.person.must_change_password);
        assert!(ts::try_login(&st, &c.login, &c.password).await.is_ok());

        // Login + parol: birinchi kirishda almashtirish shart
        let d = create(admin.clone(), State(st.clone()), Json(req("Login Oquvchi", None, Some("Oquvchi.Bir"), Some("Vaqtinchalik1"))))
            .await
            .unwrap();
        assert_eq!(d.0.person.username.as_deref(), Some("oquvchi.bir"));
        assert!(d.0.person.must_change_password);

        // Faqat parol yoki faqat login berilsa — qolgani yaratiladi; zaif parol — xato
        let a = create(admin.clone(), State(st.clone()), Json(req("A Oquvchi", None, None, Some("Vaqtinchalik1")))).await.unwrap();
        assert_eq!(a.0.person.username.as_deref(), Some("a.oquvchi"));
        let cc = create(admin.clone(), State(st.clone()), Json(req("C Oquvchi", None, Some("c.oquvchi"), None))).await.unwrap();
        assert_eq!(cc.0.credentials.as_ref().unwrap().password.len(), 10);
        assert!(create(admin.clone(), State(st.clone()), Json(req("D Oquvchi", None, Some("d.oquvchi"), Some("123")))).await.is_err());
        // Login band bo'lsa — xato
        assert!(create(admin.clone(), State(st.clone()), Json(req("E Oquvchi", None, Some("oquvchi.bir"), Some("Vaqtinchalik1")))).await.is_err());
    }
}

