//! FAQ: landing'dagi "Savol-javob" bo'limi va chatbot shu ma'lumotdan foydalanadi.
//! Uch tilda saqlanadi; ommaviy endpoint faqat e'lon qilinganlarini so'ralgan tilda qaytaradi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use validator::Validate;

use crate::{
    auth::{AuthUser, STAFF},
    error::{AppError, AppResult},
    i18n::Lang,
    modules::audit,
    state::AppState,
};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PublicFaq {
    pub id: Uuid,
    pub question: String,
    pub answer: String,
    #[serde(skip)]
    pub keywords: String,
}

pub async fn published(st: &AppState, lang: Lang) -> AppResult<Vec<PublicFaq>> {
    let (q, a) = match lang {
        Lang::Uz => ("question_uz", "answer_uz"),
        Lang::Ru => ("question_ru", "answer_ru"),
        Lang::En => ("question_en", "answer_en"),
    };
    Ok(sqlx::query_as(&format!(
        "SELECT id, {q} AS question, {a} AS answer, keywords FROM faq_items
         WHERE is_published ORDER BY position, created_at"
    ))
    .fetch_all(&st.db)
    .await?)
}

/// `GET /api/public/faq?lang=ru`
pub async fn public_list(State(st): State<AppState>) -> AppResult<Json<Vec<PublicFaq>>> {
    Ok(Json(published(&st, crate::i18n::current()).await?))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FaqItem {
    pub id: Uuid,
    pub position: i32,
    pub question_uz: String,
    pub question_ru: String,
    pub question_en: String,
    pub answer_uz: String,
    pub answer_ru: String,
    pub answer_en: String,
    pub keywords: String,
    pub is_published: bool,
    pub updated_at: DateTime<Utc>,
}

const SELECT: &str = "SELECT id, position, question_uz, question_ru, question_en, answer_uz, answer_ru, answer_en,
    keywords, is_published, updated_at FROM faq_items";

pub async fn list(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<FaqItem>>> {
    user.require(STAFF)?;
    Ok(Json(
        sqlx::query_as(&format!("{SELECT} ORDER BY position, created_at"))
            .fetch_all(&st.db)
            .await?,
    ))
}

#[derive(Debug, Deserialize, Validate)]
pub struct FaqInput {
    #[validate(range(min = 0, max = 100000))]
    pub position: i32,
    #[validate(length(min = 2, max = 300))]
    pub question_uz: String,
    #[validate(length(min = 2, max = 300))]
    pub question_ru: String,
    #[validate(length(min = 2, max = 300))]
    pub question_en: String,
    #[validate(length(min = 2, max = 3000))]
    pub answer_uz: String,
    #[validate(length(min = 2, max = 3000))]
    pub answer_ru: String,
    #[validate(length(min = 2, max = 3000))]
    pub answer_en: String,
    #[validate(length(max = 1000))]
    #[serde(default)]
    pub keywords: String,
    pub is_published: bool,
}

impl FaqInput {
    fn check(&self) -> AppResult<()> {
        self.validate()?;
        // Tasdiqlanmagan javobni e'lon qilib bo'lmaydi
        if self.is_published
            && [&self.answer_uz, &self.answer_ru, &self.answer_en]
                .iter()
                .any(|a| a.contains("TODO"))
        {
            return Err(AppError::bad("TODO belgisi bor javobni e'lon qilib bo'lmaydi"));
        }
        Ok(())
    }
}

pub async fn create(user: AuthUser, State(st): State<AppState>, Json(r): Json<FaqInput>) -> AppResult<Json<FaqItem>> {
    user.require(STAFF)?;
    r.check()?;
    let mut tx = st.db.begin().await?;
    let item: FaqItem = sqlx::query_as(
        "INSERT INTO faq_items (position, question_uz, question_ru, question_en, answer_uz, answer_ru,
            answer_en, keywords, is_published) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
         RETURNING id, position, question_uz, question_ru, question_en, answer_uz, answer_ru, answer_en,
            keywords, is_published, updated_at",
    )
    .bind(r.position)
    .bind(r.question_uz.trim())
    .bind(r.question_ru.trim())
    .bind(r.question_en.trim())
    .bind(r.answer_uz.trim())
    .bind(r.answer_ru.trim())
    .bind(r.answer_en.trim())
    .bind(r.keywords.trim())
    .bind(r.is_published)
    .fetch_one(&mut *tx)
    .await?;
    audit::log(&mut *tx, user.id, "create", "faq", item.id, json!({})).await;
    tx.commit().await?;
    Ok(Json(item))
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(r): Json<FaqInput>,
) -> AppResult<Json<FaqItem>> {
    user.require(STAFF)?;
    r.check()?;
    let mut tx = st.db.begin().await?;
    let n = sqlx::query(
        "UPDATE faq_items SET position=$2, question_uz=$3, question_ru=$4, question_en=$5, answer_uz=$6, answer_ru=$7,
            answer_en=$8, keywords=$9, is_published=$10, updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .bind(r.position)
    .bind(r.question_uz.trim())
    .bind(r.question_ru.trim())
    .bind(r.question_en.trim())
    .bind(r.answer_uz.trim())
    .bind(r.answer_ru.trim())
    .bind(r.answer_en.trim())
    .bind(r.keywords.trim())
    .bind(r.is_published)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound("FAQ"));
    }
    audit::log(&mut *tx, user.id, "update", "faq", id, json!({ "published": r.is_published })).await;
    tx.commit().await?;
    let item = sqlx::query_as(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(item))
}

pub async fn remove(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<serde_json::Value>> {
    user.require(STAFF)?;
    let mut tx = st.db.begin().await?;
    let n = sqlx::query("DELETE FROM faq_items WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound("FAQ"));
    }
    audit::log(&mut *tx, user.id, "delete", "faq", id, json!({})).await;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}
