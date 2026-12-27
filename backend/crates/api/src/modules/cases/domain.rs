//! Sof qoidalar: matnni qisqartirish va LLM tahlilini tekshirish. Baza, HTTP va LLM'siz.

use chrono::NaiveDate;
use serde_json::Value;

const REASONS: &[&str] = &["illness", "family", "transport", "work", "lost_interest", "other", "unknown"];
const SEVERITIES: &[&str] = &["low", "medium", "high"];

pub(super) fn clip(s: &str, max: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max { t.to_string() } else { t.chars().take(max).collect::<String>().trim_end().to_string() }
}

#[derive(Debug, PartialEq)]
pub struct Analysis {
    pub reason: Option<String>,
    pub reason_kind: &'static str,
    pub return_date: Option<NaiveDate>,
    pub severity: &'static str,
    pub reply: Option<String>,
}

/// LLM javobidan JSON'ni ajratib, qiymatlarni oq ro'yxat bo'yicha tekshiradi (ota-ona matni ishonchsiz kirish)
pub fn parse_analysis(raw: &str, today: NaiveDate) -> Option<Analysis> {
    let (a, b) = (raw.find('{')?, raw.rfind('}')?);
    if b <= a {
        return None;
    }
    let v: Value = serde_json::from_str(&raw[a..=b]).ok()?;
    let kind = v["reason_kind"].as_str().unwrap_or("unknown");
    let reason_kind = REASONS.iter().find(|k| **k == kind).copied().unwrap_or("unknown");
    let sev = v["severity"].as_str().unwrap_or("medium");
    let severity = SEVERITIES.iter().find(|k| **k == sev).copied().unwrap_or("medium");
    // Qaytish sanasi: haqiqiy sana va juda uzoq emas
    let return_date = v["return_date"]
        .as_str()
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .filter(|d| *d >= today - chrono::Duration::days(1) && *d <= today + chrono::Duration::days(180));
    let text = |k: &str| v[k].as_str().map(|s| clip(&s.replace('"', ""), 600)).filter(|s| !s.is_empty());
    Some(Analysis { reason: text("reason"), reason_kind, return_date, severity, reply: text("reply") })
}
