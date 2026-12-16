//! Odamlar (xodimlar, o'qituvchilar, o'quvchilar) — umumiy CRUD.
//! O'quvchini ota-ona ma'lumotlari bilan birga yaratish `students.rs` da.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::{AuthUser, Role, STAFF, hash_password},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

pub const PERSON_COLS: &str = "id, full_name, phone, username, role, status, birth_date, photo_url, bio, \
     show_on_landing, must_change_password, language, created_by, created_at";

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub username: Option<String>,
    pub role: Role,
    pub status: String,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    pub show_on_landing: bool,
    pub must_change_password: bool,
    /// Panel tili
    pub language: crate::i18n::Lang,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub role: Option<Role>,
    pub q: Option<String>,
}

pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<Person>>> {
    user.require(STAFF)?;
    let rows: Vec<Person> = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons
         WHERE deleted_at IS NULL
           AND ($1::text IS NULL OR role = $1)
           AND ($2::text IS NULL OR full_name ILIKE '%' || $2 || '%' OR phone ILIKE '%' || $2 || '%')
         ORDER BY created_at DESC LIMIT 500"
    ))
    .bind(q.role.map(|r| r.as_str()))
    .bind(q.q.filter(|s| !s.trim().is_empty()))
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize, Validate)]
pub struct CreatePerson {
    #[validate(length(min = 2, message = "Ism kamida 2 harf"))]
    pub full_name: String,
    pub phone: Option<String>,
    pub role: Role,
    #[validate(length(min = 6, message = "Parol kamida 6 belgi"))]
    pub password: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    #[serde(default)]
    pub show_on_landing: bool,
}

/// Rol ierarxiyasini tekshirib odam qo'shadi. `students.rs` ham shu funksiyadan foydalanadi.
pub async fn insert_person(tx: &mut sqlx::PgConnection, actor: &AuthUser, req: &CreatePerson) -> AppResult<Person> {
    if !actor.role.can_create(req.role) {
        return Err(AppError::Forbidden);
    }
    let hash = match &req.password {
        Some(p) => Some(hash_password(p)?),
        None => None,
    };
    let p: Person = sqlx::query_as(&format!(
        "INSERT INTO persons (full_name, phone, role, password_hash, birth_date, photo_url, bio, show_on_landing, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING {PERSON_COLS}"
    ))
    .bind(req.full_name.trim())
    .bind(req.phone.as_deref().map(normalize_phone))
    .bind(req.role.as_str())
    .bind(hash)
    .bind(req.birth_date)
    .bind(&req.photo_url)
    .bind(&req.bio)
    .bind(req.show_on_landing)
    .bind(actor.id)
    .fetch_one(&mut *tx)
    .await?;
    audit::log(
        &mut *tx,
        actor.id,
        "create",
        "person",
        p.id,
        json!({ "role": p.role, "name": p.full_name }),
    )
    .await;
    Ok(p)
}

pub async fn create(
    user: AuthUser,
    State(st): State<AppState>,
    Json(req): Json<CreatePerson>,
) -> AppResult<Json<Person>> {
    req.validate()?;
    let mut tx = st.db.begin().await?;
    let p = insert_person(&mut tx, &user, &req).await?;
    tx.commit().await?;
    Ok(Json(p))
}

pub async fn get_one(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Person>> {
    if user.id != id {
        user.require(STAFF)?;
    }
    let p: Person = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE id = $1 AND deleted_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound("Odam"))?;
    Ok(Json(p))
}

#[derive(Deserialize)]
pub struct UpdatePerson {
    pub full_name: Option<String>,
    pub phone: Option<String>,
    pub status: Option<String>,
    pub password: Option<String>,
    pub birth_date: Option<NaiveDate>,
    pub photo_url: Option<String>,
    pub bio: Option<String>,
    pub show_on_landing: Option<bool>,
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePerson>,
) -> AppResult<Json<Person>> {
    let target_role: Role = sqlx::query_scalar("SELECT role FROM persons WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Odam"))?;
    // O'zini tahrirlash mumkin; boshqani — faqat ierarxiya bo'yicha yuqoridagi xodim
    if user.id != id && !user.role.can_create(target_role) {
        return Err(AppError::Forbidden);
    }
    // Owner yagona — uni nofaol qilib bo'lmaydi (aks holda tizim egasiz qoladi)
    if target_role == Role::Owner && req.status.as_deref().is_some_and(|s| s != "active") {
        return Err(AppError::bad("Owner'ni nofaol qilib bo'lmaydi"));
    }
    if let Some(s) = &req.status
        && !["active", "inactive"].contains(&s.as_str())
    {
        return Err(AppError::bad("status: active | inactive"));
    }
    let hash = match req.password.as_deref() {
        Some(p) if p.len() < 6 => return Err(AppError::bad("Parol kamida 6 belgi")),
        Some(p) => Some(hash_password(p)?),
        None => None,
    };
    let p: Person = sqlx::query_as(&format!(
        "UPDATE persons SET
            full_name = COALESCE($2, full_name),
            phone = COALESCE($3, phone),
            status = COALESCE($4, status),
            password_hash = COALESCE($5, password_hash),
            birth_date = COALESCE($6, birth_date),
            photo_url = COALESCE($7, photo_url),
            bio = COALESCE($8, bio),
            show_on_landing = COALESCE($9, show_on_landing)
         WHERE id = $1 RETURNING {PERSON_COLS}"
    ))
    .bind(id)
    .bind(req.full_name)
    .bind(req.phone.as_deref().map(normalize_phone))
    .bind(req.status)
    .bind(hash)
    .bind(req.birth_date)
    .bind(req.photo_url)
    .bind(req.bio)
    .bind(req.show_on_landing)
    .fetch_one(&st.db)
    .await?;
    audit::log(&st.db, user.id, "update", "person", id, json!({})).await;
    Ok(Json(p))
}

/// Soft delete — tarix (yo'qlama, to'lov) saqlanib qoladi
pub async fn remove(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    let target_role: Role = sqlx::query_scalar("SELECT role FROM persons WHERE id = $1 AND deleted_at IS NULL")
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Odam"))?;
    if target_role == Role::Owner {
        return Err(AppError::bad("Owner'ni o'chirib bo'lmaydi"));
    }
    if !user.role.can_create(target_role) {
        return Err(AppError::Forbidden);
    }
    sqlx::query("UPDATE persons SET deleted_at = now(), status = 'inactive', phone = NULL WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    audit::log(&st.db, user.id, "delete", "person", id, json!({})).await;
    Ok(Json(json!({ "ok": true })))
}

/// "+998 90 123-45-67" → "+998901234567"
pub fn normalize_phone(p: &str) -> String {
    let digits: String = p.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() == 9 {
        format!("+998{digits}")
    } else {
        format!("+{digits}")
    }
}

#[cfg(test)]
mod tests {
    use super::normalize_phone;

    #[test]
    fn phones() {
        assert_eq!(normalize_phone("+998 90 123-45-67"), "+998901234567");
        assert_eq!(normalize_phone("90 123 45 67"), "+998901234567");
    }
}
