//! Vosita natijasi va xatosini LLM uchun tayyorlash.

use axum::Json;
use serde::Serialize;
use serde_json::{Value, json};

use crate::error::{AppError, AppResult};

use super::super::{MAX_LIST, MAX_RESULT_CHARS, clip};

/// Xatoni LLM'ga ko'rsatiladigan matnga aylantiradi (ichki xatolar yashiriladi)
pub(in super::super) fn app_err(e: AppError) -> String {
    match e {
        AppError::Db(_) | AppError::Other(_) => {
            tracing::warn!(error = ?e, "agent vositasida ichki xato");
            "internal error".into()
        }
        e => e.to_string(),
    }
}

pub(in super::super) fn db_err(e: sqlx::Error) -> String {
    app_err(e.into())
}

pub(in super::super) fn to_value<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|_| "internal error".to_string())
}

/// Handler natijasini JSON'ga o'giradi
pub(in super::super) fn val<T: Serialize>(r: AppResult<Json<T>>) -> Result<Value, String> {
    r.map_err(app_err).and_then(|Json(v)| to_value(v))
}

/// Uzun ro'yxat va matnni LLM uchun qisqartiradi
pub(in super::super) fn shape(v: Value) -> String {
    let v = match v {
        Value::Array(a) if a.len() > MAX_LIST => {
            json!({ "total": a.len(), "showing": MAX_LIST, "items": a.into_iter().take(MAX_LIST).collect::<Vec<_>>() })
        }
        v => v,
    };
    clip(&v.to_string(), MAX_RESULT_CHARS)
}
