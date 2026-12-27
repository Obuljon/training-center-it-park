//! Agent vositalari (Command pattern): har bir vosita — `Tool` trait'ini bajaradigan alohida tur.
//!
//! Yangi vosita qo'shish: mavzusiga mos faylda tur yozing va `REGISTRY` ga bitta qator qo'shing —
//! agent sikli, CRUD va ruxsat tekshiruvi o'zgarmaydi (Open/Closed).

mod admissions;
mod args;
mod attendance;
mod center;
mod finance;
mod output;

use std::{future::Future, pin::Pin};
use serde_json::{Value, json};

pub(super) use args::*;
pub(super) use output::*;
#[cfg(test)]
pub(super) use attendance::{AttRow, summarize_attendance};

use super::{AppState, AuthUser, Cx, ToolDef};

pub(super) type ToolFuture<'a> = Pin<Box<dyn Future<Output = Result<Value, String>> + Send + 'a>>;

#[derive(PartialEq, Clone, Copy)]
pub(super) enum Kind {
    Read,
    Write,
}

/// Bitta agent vositasi: LLM'ga tavsifi va bajarilishi
pub(super) trait Tool: Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    /// Argumentlarning JSON Schema'si
    fn parameters(&self) -> Value;
    /// Ma'lumotni o'zgartiradigan vosita `Write` — foydalanuvchi tasdiqlamaguncha bajarilmaydi
    fn kind(&self) -> Kind {
        Kind::Read
    }
    /// Tasdiqlash kartasi: argumentlarni tekshiradi va foydalanuvchi ko'radigan nomlarni qaytaradi.
    /// Har bir `Write` vosita buni yozishi shart.
    fn preview<'a>(&'a self, _cx: &'a Cx, _args: &'a Value) -> ToolFuture<'a> {
        Box::pin(async { Err("this tool has no preview".into()) })
    }
    /// Vositani bajaradi (ruxsat va tenant tekshiruvi — chaqirilgan handler'da)
    fn run<'a>(&'a self, cx: &'a Cx, args: &'a Value) -> ToolFuture<'a>;
}

/// Hamma vositalar; tartib — panelda va LLM'da ko'rinadigan tartib
const REGISTRY: &[&dyn Tool] = &[
    &center::GetDashboard,
    &center::FindStudents,
    &center::ListGroups,
    &finance::ListDebtors,
    &finance::GetStudentBilling,
    &admissions::ListLeads,
    &attendance::GetAttendanceSummary,
    &attendance::GetStudentAttendance,
    &attendance::ListCases,
    &admissions::EnrollStudents,
    &finance::RecordPayment,
    &admissions::UpdateLead,
    &admissions::ConvertLead,
    &finance::SendDebtReminders,
    &attendance::SendCaseMessage,
];

pub(super) fn names() -> Vec<&'static str> {
    REGISTRY.iter().map(|t| t.name()).collect()
}

pub(super) fn find(name: &str) -> Option<&'static dyn Tool> {
    REGISTRY.iter().copied().find(|t| t.name() == name)
}

/// LLM'ga beriladigan tavsiflar: `ask_user` doim, qolganlari — agentga ruxsat etilganlari
pub(super) fn definitions(allowed: &[String]) -> Vec<ToolDef> {
    let ask = ToolDef {
        name: "ask_user",
        description: "Ask the admin a question and wait for the answer. Use it when information is missing or ambiguous. Optionally offer up to 6 short choices.",
        parameters: object(json!({ "question": { "type": "string" }, "choices": { "type": "array", "items": { "type": "string" } } }), &["question"]),
    };
    let tools = REGISTRY
        .iter()
        .filter(|t| allowed.iter().any(|a| a == t.name()))
        .map(|t| ToolDef { name: t.name(), description: t.description(), parameters: t.parameters() });
    std::iter::once(ask).chain(tools).collect()
}

#[cfg(test)]
pub(super) async fn run_tool(cx: &Cx, name: &str, args: &Value) -> Result<Value, String> {
    find(name).ok_or("unknown tool")?.run(cx, args).await
}

/// Handler'lar kutadigan (egalik qilinadigan) holat va foydalanuvchi
fn owned(cx: &Cx) -> (AppState, AuthUser) {
    (cx.st.clone(), cx.user.clone())
}
