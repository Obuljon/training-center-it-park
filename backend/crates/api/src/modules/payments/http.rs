//! HTTP marshrutlari: so'rovni o'qiydi, service'ni chaqiradi, javobni o'raydi.

use axum::{
    Json,
    extract::{Path, State},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{auth::AuthUser, error::AppResult, state::AppState};

use super::{Billing, Debtor, FeeReq, PayReq, PaymentService, RemindReq, RemindResult, VoidReq};

/// GET /students/{id}/billing
pub async fn billing(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Billing>> {
    Ok(Json(PaymentService::new(&st, &user)?.billing(id).await?))
}

/// PUT /groups/{id}/students/{student_id}/fee
pub async fn set_fee(
    user: AuthUser,
    State(st): State<AppState>,
    Path((group_id, student_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<FeeReq>,
) -> AppResult<Json<Value>> {
    PaymentService::new(&st, &user)?.set_fee(group_id, student_id, req).await?;
    Ok(Json(json!({ "ok": true })))
}

/// POST /students/{id}/payments
pub async fn pay(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(req): Json<PayReq>) -> AppResult<Json<Billing>> {
    Ok(Json(PaymentService::new(&st, &user)?.pay(id, req).await?))
}

/// POST /payments/{id}/void
pub async fn void(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(req): Json<VoidReq>) -> AppResult<Json<Billing>> {
    Ok(Json(PaymentService::new(&st, &user)?.void(id, req).await?))
}

/// GET /payments/debtors
pub async fn debtors(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<Debtor>>> {
    Ok(Json(PaymentService::new(&st, &user)?.debtors().await?))
}

/// POST /payments/remind — avval `confirm: false` bilan ko'rib chiqiladi, keyin `confirm: true` navbatga qo'yadi
pub async fn remind(user: AuthUser, State(st): State<AppState>, Json(req): Json<RemindReq>) -> AppResult<Json<RemindResult>> {
    Ok(Json(PaymentService::new(&st, &user)?.remind(req).await?))
}
