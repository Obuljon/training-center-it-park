//! HTTP marshrutlari: so'rovni o'qiydi, service'ni chaqiradi, javobni o'raydi.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{auth::AuthUser, error::AppResult, state::AppState};

use super::{CaseRow, CaseService, CloseReq, ListQuery, SendReq, TextReq};

type Reply = AppResult<Json<Value>>;

fn done() -> Reply {
    Ok(Json(json!({ "ok": true })))
}

pub async fn list(user: AuthUser, State(st): State<AppState>, Query(q): Query<ListQuery>) -> AppResult<Json<Vec<CaseRow>>> {
    Ok(Json(CaseService::new(&st, &user)?.list(q.status).await?))
}

pub async fn run(user: AuthUser, State(st): State<AppState>) -> Reply {
    let opened = CaseService::new(&st, &user)?.scan().await?;
    Ok(Json(json!({ "opened": opened })))
}

pub async fn edit(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<TextReq>) -> Reply {
    CaseService::new(&st, &user)?.edit(id, &r.text).await?;
    done()
}

pub async fn send(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<SendReq>) -> Reply {
    CaseService::new(&st, &user)?.send(id, r.text).await?;
    done()
}

pub async fn reject(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<CloseReq>) -> Reply {
    CaseService::new(&st, &user)?.reject(id, r.note.as_deref()).await?;
    done()
}

pub async fn close(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<CloseReq>) -> Reply {
    CaseService::new(&st, &user)?.close(id, r.note.as_deref()).await?;
    done()
}

pub async fn reply(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<TextReq>) -> Reply {
    let a = CaseService::new(&st, &user)?.record_reply(id, &r.text).await?;
    Ok(Json(json!({ "ok": true, "severity": a.severity, "reason_kind": a.reason_kind })))
}

pub async fn answer(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<TextReq>) -> Reply {
    CaseService::new(&st, &user)?.answer(id, &r.text).await?;
    done()
}
