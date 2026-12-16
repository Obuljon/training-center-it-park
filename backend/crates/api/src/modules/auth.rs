use axum::{Json, extract::State};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    auth::{AuthUser, Role, issue_token, verify_password},
    error::{AppError, AppResult},
    modules::persons::{PERSON_COLS, Person},
    state::AppState,
};

#[derive(Deserialize)]
pub struct LoginReq {
    pub phone: String,
    pub password: String,
}

pub async fn login(
    State(st): State<AppState>,
    Json(req): Json<LoginReq>,
) -> AppResult<Json<Value>> {
    let row: Option<(uuid::Uuid, Role, Option<String>, String)> = sqlx::query_as(
        "SELECT id, role, password_hash, status FROM persons WHERE phone = $1 AND deleted_at IS NULL",
    )
    .bind(req.phone.trim())
    .fetch_optional(&st.db)
    .await?;

    let Some((id, role, Some(hash), status)) = row else {
        return Err(AppError::bad("Telefon yoki parol noto'g'ri"));
    };
    if status != "active" || !verify_password(&req.password, &hash) {
        return Err(AppError::bad("Telefon yoki parol noto'g'ri"));
    }
    let token = issue_token(&st, id, role)?;
    let person: Person =
        sqlx::query_as(&format!("SELECT {PERSON_COLS} FROM persons WHERE id = $1"))
            .bind(id)
            .fetch_one(&st.db)
            .await?;
    Ok(Json(json!({ "token": token, "user": person })))
}

pub async fn me(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Person>> {
    let p: Person = sqlx::query_as(&format!(
        "SELECT {PERSON_COLS} FROM persons WHERE id = $1 AND deleted_at IS NULL"
    ))
    .bind(user.id)
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::Unauthorized)?;
    Ok(Json(p))
}
