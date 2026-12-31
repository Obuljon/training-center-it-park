//! So'rov va javob tuzilmalari (API shartnomasi).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct CaseRow {
    pub id: Uuid,
    pub status: String,
    pub student_id: Uuid,
    pub student_name: String,
    pub group_name: String,
    pub course_name: String,
    pub parent_name: String,
    pub parent_phone: String,
    pub absent_count: i32,
    pub language: String,
    pub draft_text: String,
    pub ai_written: bool,
    pub sent_at: Option<DateTime<Utc>>,
    pub parent_reply: Option<String>,
    pub replied_at: Option<DateTime<Utc>>,
    pub reason: Option<String>,
    pub reason_kind: Option<String>,
    pub return_date: Option<NaiveDate>,
    pub severity: Option<String>,
    pub suggested_reply: Option<String>,
    pub closed_note: Option<String>,
    /// Yuborilgan xabarning navbatdagi holati (pending/sent/failed/expired...)
    pub delivery: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub status: Option<String>,
}

#[derive(Deserialize)]
pub struct TextReq {
    pub text: String,
}

#[derive(Deserialize)]
pub struct SendReq {
    /// Berilsa — yuborishdan oldin matn shunga almashtiriladi (tahrirlab yuborish)
    pub text: Option<String>,
}

#[derive(Deserialize)]
pub struct CloseReq {
    pub note: Option<String>,
}
