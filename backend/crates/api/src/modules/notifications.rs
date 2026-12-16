use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, STAFF},
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct NotificationRow {
    pub id: Uuid,
    pub kind: String,
    pub student_name: String,
    pub parent_name: String,
    pub parent_phone: String,
    pub telegram_username: Option<String>,
    pub send_text: bool,
    pub send_voice: bool,
    pub text: String,
    pub language: String,
    pub status: String,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub send_after: DateTime<Utc>,
    pub sent_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub status: Option<String>,
}

pub async fn list(
    user: AuthUser,
    State(st): State<AppState>,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<NotificationRow>>> {
    user.require(STAFF)?;
    let rows = sqlx::query_as(
        "SELECT n.id, n.kind, s.full_name AS student_name, pc.full_name AS parent_name, pc.phone AS parent_phone,
                pc.telegram_username, n.send_text, n.send_voice, n.text, n.language, n.status, n.attempts, n.last_error,
                n.send_after, n.sent_at, n.created_at
         FROM notification_jobs n
         JOIN persons s ON s.id = n.student_id
         JOIN parent_contacts pc ON pc.id = n.parent_contact_id
         WHERE ($1::text IS NULL OR n.status = $1)
         ORDER BY n.created_at DESC LIMIT 300",
    )
    .bind(q.status)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

pub async fn retry(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    let r = sqlx::query(
        "UPDATE notification_jobs SET status = 'pending', attempts = 0, last_error = NULL, send_after = now()
         WHERE id = $1 AND status IN ('failed','cancelled')",
    )
    .bind(id)
    .execute(&st.db)
    .await?;
    if r.rows_affected() == 0 {
        return Err(AppError::Conflict(
            "Faqat xato yoki bekor qilingan xabarni qayta yuborish mumkin".into(),
        ));
    }
    Ok(Json(json!({ "ok": true })))
}
