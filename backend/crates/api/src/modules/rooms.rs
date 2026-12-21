use axum::{
    Json,
    extract::{Path, State},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, STAFF},
    error::AppResult,
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Room {
    pub id: Uuid,
    pub name: String,
    pub capacity: i32,
}

#[derive(Deserialize)]
pub struct RoomInput {
    pub name: String,
    pub capacity: i32,
}

pub async fn list(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<Room>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    Ok(Json(
        sqlx::query_as("SELECT id, name, capacity FROM rooms WHERE ($1::uuid IS NULL OR tenant_id = $1) ORDER BY name")
            .bind(user.scope())
            .fetch_all(&st.db)
            .await?,
    ))
}

pub async fn create(user: AuthUser, State(st): State<AppState>, Json(r): Json<RoomInput>) -> AppResult<Json<Room>> {
    user.require(STAFF)?;
    Ok(Json(
        sqlx::query_as("INSERT INTO rooms (name, capacity, tenant_id) VALUES ($1,$2,$3) RETURNING id, name, capacity")
            .bind(r.name.trim())
            .bind(r.capacity)
            .bind(user.scope())
            .fetch_one(&st.db)
            .await?,
    ))
}

pub async fn remove(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    crate::tenant::ensure_room(&st, &user, id).await?;
    sqlx::query("DELETE FROM rooms WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Holiday {
    pub date: NaiveDate,
    pub name: String,
}

pub async fn list_holidays(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<Holiday>>> {
    user.require(&[Role::Owner, Role::Admin, Role::Manager, Role::Teacher])?;
    Ok(Json(
        sqlx::query_as("SELECT date, name FROM holidays ORDER BY date")
            .fetch_all(&st.db)
            .await?,
    ))
}

/// Eslatma: bayram qo'shilganda allaqachon yaratilgan darslar avtomatik ko'chmaydi —
/// ularni dars sahifasidan "bekor qilish" yoki "ko'chirish" kerak.
pub async fn create_holiday(
    user: AuthUser,
    State(st): State<AppState>,
    Json(h): Json<Holiday>,
) -> AppResult<Json<Holiday>> {
    user.require(STAFF)?;
    Ok(Json(
        sqlx::query_as(
            "INSERT INTO holidays (date, name) VALUES ($1,$2)
             ON CONFLICT (date) DO UPDATE SET name = EXCLUDED.name RETURNING date, name",
        )
        .bind(h.date)
        .bind(h.name)
        .fetch_one(&st.db)
        .await?,
    ))
}

pub async fn remove_holiday(
    user: AuthUser,
    State(st): State<AppState>,
    Path(date): Path<NaiveDate>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    sqlx::query("DELETE FROM holidays WHERE date = $1")
        .bind(date)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "ok": true })))
}
