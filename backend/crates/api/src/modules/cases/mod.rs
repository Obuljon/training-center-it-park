//! Davomat nazoratchisi: ketma-ket dars qoldirgan o'quvchi uchun "case" ochiladi, LLM ota-onaga xabar matnini yozadi,
//! menejer tasdiqlaydi (Yuborish / Tahrirlash / Rad etish). Ota-ona javobi LLM'da tahlil qilinadi
//! (sabab, qaytish sanasi, jiddiylik + javob matni), menejer yana tasdiqlaydi yoki case yopiladi.
//! Hech narsa menejer tasdig'isiz ota-onaga ketmaydi. Xabar `notification_jobs` navbatiga tushadi.
//!
//! Qatlamlar: `http` → `service` (menejer amallari) / `automation` (fon ishlari) → `repo` (SQL), `writer` (LLM).

mod automation;
mod domain;
mod dto;
mod http;
mod repo;
mod service;
#[cfg(test)]
mod tests;
mod writer;

pub use automation::{analyse_pending, scan};
pub use domain::*;
pub use dto::*;
pub use http::*;
pub use service::CaseService;
