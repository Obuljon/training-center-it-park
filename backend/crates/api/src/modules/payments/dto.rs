//! So'rov va javob tuzilmalari (API shartnomasi).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Balance, Period};

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Payment {
    pub id: Uuid,
    pub amount: i64,
    pub paid_at: NaiveDate,
    pub method: String,
    pub note: Option<String>,
    pub created_by_name: String,
    pub created_at: DateTime<Utc>,
    pub voided_at: Option<DateTime<Utc>>,
    pub void_reason: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FeeRow {
    pub group_id: Uuid,
    pub group_name: String,
    pub course_name: String,
    pub status: String,
    pub monthly_fee: Option<i64>,
    pub billing_start: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct Billing {
    pub balance: Balance,
    pub grace_days: i64,
    pub period_days: i64,
    pub fees: Vec<FeeRow>,
    pub periods: Vec<Period>,
    pub payments: Vec<Payment>,
}

#[derive(Debug, Deserialize)]
pub struct FeeReq {
    /// Butun so'm. `null` yoki 0 — to'lov hisoblanmaydi
    pub monthly_fee: Option<i64>,
    /// Birinchi davr boshlanadigan sana (bo'sh bo'lsa — bugun). Faqat narx birinchi marta qo'yilganda
    pub billing_start: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct PayReq {
    pub amount: i64,
    pub method: String,
    pub paid_at: Option<NaiveDate>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VoidReq {
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct Debtor {
    pub student_id: Uuid,
    pub full_name: String,
    pub phone: Option<String>,
    pub debt: i64,
    pub overdue: i64,
    pub days_overdue: i64,
    pub groups: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct RemindReq {
    /// Bo'sh yoki berilmasa — muddati o'tgan barcha o'quvchilar
    pub student_ids: Option<Vec<Uuid>>,
    /// `false` — faqat ko'rib chiqish (hech narsa yuborilmaydi); `true` — navbatga qo'yish
    #[serde(default)]
    pub confirm: bool,
}

#[derive(Debug, Serialize)]
pub struct Sample {
    pub lang: String,
    pub student_name: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct RemindResult {
    pub confirmed: bool,
    /// Eslatma ketadigan o'quvchilar
    pub students: usize,
    /// Ketadigan xabarlar (ota-onalar soni)
    pub messages: usize,
    /// Faol ota-onasi yo'q (yoki xabar o'chirilgan) o'quvchilar
    pub skipped_no_parent: usize,
    /// So'nggi kunlarda allaqachon eslatma olgan ota-onalar
    pub skipped_recent: usize,
    pub cooldown_days: i32,
    /// Telegram xabarnomalari yoqilganmi (o'chiq bo'lsa xabarlar navbatda kutadi)
    pub telegram_enabled: bool,
    /// Har tildan bittadan namuna matn
    pub sample: Vec<Sample>,
}
