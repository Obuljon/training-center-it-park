//! O'quvchi to'lovlari (owner, admin, menejer).
//!
//! - Oylik summa har o'quvchi × guruh uchun alohida (`enrollments.monthly_fee`).
//! - To'lov davri: `billing_start` dan boshlab har 30 kun. Davr boshlanganda summa `charges` ga yoziladi va qotadi.
//! - To'lovlar eng eski to'lanmagan davrdan boshlab yopiladi (barcha guruhlar bo'yicha), ortig'i keyingi davrga o'tadi.
//! - Qoldiq saqlanmaydi: hisoblar va bekor qilinmagan to'lovlardan har safar hisoblanadi.
//! - To'lov yozuvi o'zgartirilmaydi: xato bo'lsa sabab bilan bekor qilinadi.
//!
//! Qatlamlar: `http` (marshrutlar) → `service` (qoidalar, ruxsat) → `repo` (SQL); `domain` — sof hisob-kitob.

mod domain;
mod dto;
mod http;
mod repo;
mod service;
#[cfg(test)]
mod tests;

pub use domain::*;
pub use dto::*;
pub use http::*;
pub use repo::accrue;
pub use service::PaymentService;

/// Davr uzunligi (kun)
pub const PERIOD_DAYS: i64 = 30;
/// Davr boshlanganidan shuncha kun o'tgach to'lanmagan summa "qarz" hisoblanadi
pub const GRACE_DAYS: i64 = 3;
