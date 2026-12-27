//! Menejerning davomat ishlari ustidagi amallari. HTTP handler'lar va agent vositalari shu service orqali ishlaydi.

use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, STAFF},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

use super::{
    Analysis, CaseRow, automation, clip,
    repo::{self, CaseCtx},
};

const MAX_TEXT: usize = 1500;
const MAX_NOTE: usize = 300;

/// Ruxsat yaratishda tekshiriladi, tenant — har bir amalda
pub struct CaseService<'a> {
    st: &'a AppState,
    user: &'a AuthUser,
}

impl<'a> CaseService<'a> {
    pub fn new(st: &'a AppState, user: &'a AuthUser) -> AppResult<Self> {
        user.require(STAFF)?;
        Ok(Self { st, user })
    }

    pub async fn list(&self, status: Option<String>) -> AppResult<Vec<CaseRow>> {
        Ok(repo::list(&self.st.db, status, self.user.scope()).await?)
    }

    pub async fn get(&self, id: Uuid) -> AppResult<CaseRow> {
        repo::get(&self.st.db, self.user.scope(), id).await?.ok_or(AppError::NotFound("Case"))
    }

    /// Skanerni qo'lda ishga tushirish (faqat o'z markazi)
    pub async fn scan(&self) -> AppResult<usize> {
        Ok(automation::scan(self.st, self.user.scope()).await?)
    }

    /// Tahrirlash: faqat tasdiq kutayotgan xabar matni
    pub async fn edit(&self, id: Uuid, text: &str) -> AppResult<()> {
        self.case_in(id, &["pending_approval"]).await?;
        repo::set_draft(&self.st.db, id, &valid_text(text)?).await?;
        Ok(())
    }

    /// Yuborish: tasdiq kutayotgan xabar → navbat → "javob kutilmoqda". `text` berilsa — tahrirlab yuborish.
    pub async fn send(&self, id: Uuid, text: Option<String>) -> AppResult<()> {
        let c = self.case_in(id, &["pending_approval"]).await?;
        let text = match text {
            Some(t) => valid_text(&t)?,
            None => repo::draft_text(&self.st.db, id).await?,
        };
        // Holat va navbat bitta tranzaksiyada: biri yozilmasa, ikkinchisi ham yozilmaydi.
        // Holat avval o'zgaradi: ikki marta bosilsa ikkinchisi 0 qator topadi va xabar takror ketmaydi.
        let mut tx = self.st.db.begin().await?;
        if !repo::mark_sent(&mut *tx, id, &text).await? {
            return Err(wrong_status());
        }
        let job = repo::queue_message(&mut *tx, &c, &text).await?;
        repo::set_job(&mut *tx, id, job).await?;
        tx.commit().await?;
        self.log("case_send", id, json!({ "student_id": c.student_id })).await;
        Ok(())
    }

    /// Rad etish: xabar yuborilmaydi
    pub async fn reject(&self, id: Uuid, note: Option<&str>) -> AppResult<()> {
        self.case_in(id, &["pending_approval"]).await?;
        repo::finish(&self.st.db, id, "rejected", short_note(note)).await?;
        self.log("case_reject", id, json!({})).await;
        Ok(())
    }

    /// Case'ni yopish (javob kutilayotgan yoki tahlil ko'rilayotgan holatda)
    pub async fn close(&self, id: Uuid, note: Option<&str>) -> AppResult<()> {
        self.case_in(id, &["awaiting_reply", "reply_review"]).await?;
        repo::finish(&self.st.db, id, "closed", short_note(note)).await?;
        self.log("case_close", id, json!({})).await;
        Ok(())
    }

    /// Ota-ona javobini qo'lda qayd etish (Telegram orqali kelmagan bo'lsa, masalan telefonda aytilgan)
    pub async fn record_reply(&self, id: Uuid, text: &str) -> AppResult<Analysis> {
        let c = self.case_in(id, &["awaiting_reply"]).await?;
        let text = valid_text(text)?;
        let a = automation::apply_reply(self.st, &c, id, &text).await?.ok_or_else(wrong_status)?;
        self.log("case_reply", id, json!({ "severity": a.severity })).await;
        Ok(a)
    }

    /// Ota-onaga javob yuborish (tahrirlangan bo'lishi mumkin) va case'ni yopish
    pub async fn answer(&self, id: Uuid, text: &str) -> AppResult<()> {
        let c = self.case_in(id, &["reply_review"]).await?;
        let text = valid_text(text)?;
        let mut tx = self.st.db.begin().await?;
        if !repo::close_answered(&mut *tx, id, &text).await? {
            return Err(wrong_status());
        }
        repo::queue_message(&mut *tx, &c, &text).await?;
        tx.commit().await?;
        self.log("case_answer", id, json!({})).await;
        Ok(())
    }

    /// O'z markazidagi, ruxsat etilgan holatdagi case
    async fn case_in(&self, id: Uuid, statuses: &[&str]) -> AppResult<CaseCtx> {
        let c = repo::find(&self.st.db, self.user.scope(), id).await?.ok_or(AppError::NotFound("Case"))?;
        if !statuses.contains(&c.status.as_str()) {
            return Err(wrong_status());
        }
        Ok(c)
    }

    async fn log(&self, action: &str, id: Uuid, payload: serde_json::Value) {
        audit::log(&self.st.db, self.user.id, action, "agent_case", id, payload).await;
    }
}

fn wrong_status() -> AppError {
    AppError::Conflict("Case bu holatda bu amalni qabul qilmaydi".into())
}

fn short_note(note: Option<&str>) -> Option<String> {
    note.map(|n| clip(n, MAX_NOTE)).filter(|n| !n.is_empty())
}

fn valid_text(s: &str) -> AppResult<String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(AppError::bad("Xabar matni bo'sh bo'lmasin"));
    }
    if t.chars().count() > MAX_TEXT {
        return Err(AppError::bad("Xabar matni 1500 belgidan oshmasin"));
    }
    Ok(t.to_string())
}
