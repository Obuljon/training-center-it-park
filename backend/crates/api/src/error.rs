use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Avtorizatsiya talab qilinadi")]
    Unauthorized,
    #[error("Bu amal uchun ruxsat yo'q")]
    Forbidden,
    #[error("Davom etishdan oldin login va parolni yangilang")]
    PasswordChangeRequired,
    #[error("Davom etishdan oldin emailingizni tasdiqlang")]
    EmailRequired,
    /// Frontend `error == "captcha"` ni ko'rib, yangi captcha so'raydi
    #[error("{0}")]
    Captcha(&'static str),
    #[error("{0}")]
    TooManyRequests(&'static str),
    #[error("{0} topilmadi")]
    NotFound(&'static str),
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Conflict(String),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl AppError {
    pub fn bad(msg: impl Into<String>) -> Self {
        Self::BadRequest(msg.into())
    }
}

impl From<validator::ValidationErrors> for AppError {
    fn from(e: validator::ValidationErrors) -> Self {
        Self::BadRequest(e.to_string())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            AppError::PasswordChangeRequired => (StatusCode::FORBIDDEN, "password_change_required"),
            AppError::EmailRequired => (StatusCode::FORBIDDEN, "email_required"),
            AppError::Captcha(_) => (StatusCode::BAD_REQUEST, "captcha"),
            AppError::TooManyRequests(_) => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            AppError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            AppError::Db(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, "not_found"),
            AppError::Db(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                return (
                    StatusCode::CONFLICT,
                    Json(json!({ "error": "conflict", "message": crate::i18n::t("Bunday yozuv allaqachon mavjud (masalan, telefon raqam)") })),
                )
                    .into_response();
            }
            AppError::Db(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "bad_request", "message": crate::i18n::t("Bog'langan yozuv topilmadi — sahifani yangilang") })),
                )
                    .into_response();
            }
            AppError::Db(_) | AppError::Other(_) => {
                tracing::error!(error = ?self, "ichki xato");
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "internal", "message": crate::i18n::t("Serverda xato yuz berdi") })),
                )
                    .into_response();
            }
        };
        (
            status,
            Json(json!({ "error": code, "message": crate::i18n::t(&self.to_string()) })),
        )
            .into_response()
    }
}
