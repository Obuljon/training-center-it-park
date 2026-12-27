use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role, STAFF},
    error::{AppError, AppResult},
    modules::{
        audit,
        persons::{CreatePerson, insert_person},
    },
    state::AppState,
};
use crate::modules::persons::{generate_login, temporary_password};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Lead {
    pub id: Uuid,
    pub full_name: String,
    pub phone: String,
    pub course_id: Option<Uuid>,
    pub course_name: Option<String>,
    pub group_id: Option<Uuid>,
    pub source: String,
    pub status: String,
    pub note: Option<String>,
    pub assigned_manager_id: Option<Uuid>,
    pub student_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

const LEAD_SELECT: &str = "SELECT l.id, l.full_name, l.phone, l.course_id, c.name AS course_name, l.group_id, l.source,
    l.status, l.note, l.assigned_manager_id, l.student_id, l.created_at
    FROM leads l LEFT JOIN courses c ON c.id = l.course_id";

#[derive(Deserialize)]
pub struct ListQuery {
    pub status: Option<String>,
    /// landing | chatbot — qayerdan kelgani bo'yicha filtr
    pub source: Option<String>,
}

pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<Lead>>> {
    user.require(STAFF)?;
    let rows = sqlx::query_as(&format!(
        "{LEAD_SELECT} WHERE ($1::text IS NULL OR l.status = $1) AND ($2::text IS NULL OR l.source = $2)
         ORDER BY l.created_at DESC LIMIT 500"
    ))
    .bind(q.status)
    .bind(q.source)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct UpdateLead {
    pub status: Option<String>,
    pub note: Option<String>,
    pub assigned_manager_id: Option<Uuid>,
    pub group_id: Option<Uuid>,
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(r): Json<UpdateLead>,
) -> AppResult<Json<Lead>> {
    user.require(STAFF)?;
    if let Some(s) = &r.status
        && !["new", "contacted", "trial", "enrolled", "rejected"].contains(&s.as_str())
    {
        return Err(AppError::bad("Noto'g'ri status"));
    }
    sqlx::query(
        "UPDATE leads SET status = COALESCE($2,status), note = COALESCE($3,note),
            assigned_manager_id = COALESCE($4, assigned_manager_id), group_id = COALESCE($5, group_id) WHERE id = $1",
    )
    .bind(id)
    .bind(r.status)
    .bind(r.note)
    .bind(r.assigned_manager_id)
    .bind(r.group_id)
    .execute(&st.db)
    .await?;
    let lead = sqlx::query_as(&format!("{LEAD_SELECT} WHERE l.id = $1"))
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(lead))
}

/// Lidni o'quvchiga aylantirish (ixtiyoriy guruhga qo'shib)
pub async fn convert(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    let lead: Lead = sqlx::query_as(&format!("{LEAD_SELECT} WHERE l.id = $1"))
        .bind(id)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound("Lid"))?;
    if lead.student_id.is_some() {
        return Err(AppError::Conflict("Lid allaqachon o'quvchiga aylantirilgan".into()));
    }
    let mut tx = st.db.begin().await?;
    let password = temporary_password();
    let req = CreatePerson {
        username: Some(generate_login(&mut tx, &lead.full_name).await?),
        password: Some(password.clone()),
        ..CreatePerson::basic(lead.full_name.clone(), Some(lead.phone.clone()), Role::Student)
    };
    let p = insert_person(&mut tx, &user, &req).await?;
    if let Some(gid) = lead.group_id {
        crate::modules::groups::enroll_in_tx(&mut tx, gid, p.id).await?;
    }
    sqlx::query("UPDATE leads SET status = 'enrolled', student_id = $2 WHERE id = $1")
        .bind(id)
        .bind(p.id)
        .execute(&mut *tx)
        .await?;
    audit::log(&mut *tx, user.id, "convert", "lead", id, json!({ "student": p.id })).await;
    tx.commit().await?;
    let credentials = json!({ "login": p.username, "password": password });
    Ok(Json(json!({ "ok": true, "student_id": p.id, "credentials": credentials })))
}
