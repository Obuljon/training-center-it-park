//! AI provayderlariga bitta oddiy "chat" so'rovi (kalitni sinash uchun).
//!
//! Anthropic, Gemini va OpenAI formatidagi provayderlar (OpenAI, Mistral, DeepSeek, Groq) — har birining o'z
//! so'rov/javob shakli. Xato holatlari provayderga bog'liq bo'lmagan kodlarga keltiriladi ([`Failure`]).

use reqwest::Client;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct Msg {
    /// "user" yoki "assistant"
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Kalit noto'g'ri, o'chirilgan yoki ruxsati yo'q (401/403)
    InvalidKey,
    /// Limit yoki hisob tugagan (429)
    RateLimited,
    /// Model topilmadi (404)
    ModelNotFound,
    /// Provayderga ulanib bo'lmadi / vaqt tugadi
    Network,
    /// Provayder band yoki vaqtincha ishlamayapti (408/500/502/503/504) — keyinroq qayta urinish kerak
    Unavailable,
    /// Boshqa xato yoki kutilmagan javob
    Provider,
}

impl Failure {
    pub fn code(self) -> &'static str {
        match self {
            Failure::InvalidKey => "invalid_key",
            Failure::RateLimited => "rate_limited",
            Failure::ModelNotFound => "model_not_found",
            Failure::Network => "network",
            Failure::Unavailable => "unavailable",
            Failure::Provider => "provider_error",
        }
    }
}

#[derive(Debug)]
pub struct Error {
    pub kind: Failure,
    pub status: Option<u16>,
    /// Provayderning qisqartirilgan xato matni (kalit yashirilgan)
    pub detail: String,
}

/// Provayderning standart (arzon) modeli
pub fn default_model(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "claude-haiku-5-5",
        "openai" => "gpt-4o-mini",
        "gemini" => "gemini-3.5-flash-lite",
        "mistral" => "mistral-small-latest",
        "deepseek" => "deepseek-chat",
        "groq" => "openai/gpt-oss-20b",
        _ => "",
    }
}

/// Provayderning standart murojaat manzili (to'liq URL). Gemini'da `{model}` o'rniga model nomi qo'yiladi.
pub fn default_endpoint(provider: &str) -> &'static str {
    match provider {
        "anthropic" => "https://api.anthropic.com/v1/messages",
        "openai" => "https://api.openai.com/v1/chat/completions",
        // Google'ning OpenAI-mos endpoint'i (WALL-E loyihasidagi kabi): Bearer kalit, chat/completions
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
        "mistral" => "https://api.mistral.ai/v1/chat/completions",
        "deepseek" => "https://api.deepseek.com/chat/completions",
        "groq" => "https://api.groq.com/openai/v1/responses",
        _ => "",
    }
}

/// Saqlangan manzil (bo'lsa) yoki standarti; `{model}` almashtirilgan
pub fn endpoint_url(provider: &str, custom: Option<&str>, model: &str) -> String {
    custom.filter(|c| !c.trim().is_empty()).unwrap_or_else(|| default_endpoint(provider)).replace("{model}", model)
}

/// So'rov/javob shakli: provayder oilasi + manzil oxiri (`/responses` — OpenAI Responses API)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    Anthropic,
    Gemini,
    /// Gemini Interactions API (`/interactions`): `input` + javobda `steps`
    Interactions,
    Chat,
    Responses,
}

fn path_ends(url: &str, suffix: &str) -> bool {
    url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/').ends_with(suffix)
}

fn wire(provider: &str, url: &str) -> Wire {
    match provider {
        "anthropic" => Wire::Anthropic,
        "gemini" if path_ends(url, "/interactions") => Wire::Interactions,
        // Gemini'ning OpenAI-mos manzili — oddiy chat/completions
        "gemini" if path_ends(url, "/chat/completions") => Wire::Chat,
        "gemini" => Wire::Gemini,
        _ if path_ends(url, "/responses") => Wire::Responses,
        _ => Wire::Chat,
    }
}

/// Provayderdan javob matnini oladi. `url` — to'liq murojaat manzili (testda soxta server).
pub async fn complete(
    http: &Client,
    url: &str,
    provider: &str,
    key: &str,
    model: &str,
    messages: &[Msg],
) -> Result<String, Error> {
    complete_with(http, url, provider, key, model, None, messages).await
}

/// [`complete`] + tizim ko'rsatmasi (`system`): har provayderning o'z maydoniga qo'yiladi.
pub async fn complete_with(
    http: &Client,
    url: &str,
    provider: &str,
    key: &str,
    model: &str,
    system: Option<&str>,
    messages: &[Msg],
) -> Result<String, Error> {
    complete_sized(http, url, provider, key, model, system, messages, 1024).await
}

/// Javob uzunligi (`max_tokens`) tanlanadigan variant; uzun javobga ko'proq vaqt ham beriladi
#[allow(clippy::too_many_arguments)]
pub async fn complete_sized(
    http: &Client,
    url: &str,
    provider: &str,
    key: &str,
    model: &str,
    system: Option<&str>,
    messages: &[Msg],
    max_tokens: u32,
) -> Result<String, Error> {
    let chat_msgs = || messages.iter().map(|m| json!({ "role": m.role, "content": m.content })).collect::<Vec<_>>();
    // OpenAI uslubidagi formatlarda tizim ko'rsatmasi — birinchi "system" xabar
    let with_system = || {
        let mut v = system.map(|sys| vec![json!({ "role": "system", "content": sys })]).unwrap_or_default();
        v.extend(chat_msgs());
        v
    };
    let w = wire(provider, url);
    let req = match w {
        Wire::Anthropic => {
            let mut body = json!({ "model": model, "max_tokens": max_tokens, "messages": chat_msgs() });
            if let Some(sys) = system {
                body["system"] = json!(sys);
            }
            http.post(url).header("x-api-key", key).header("anthropic-version", "2026-10-21").json(&body)
        }
        Wire::Gemini => {
            let mut body = json!({
                "contents": messages.iter().map(|m| json!({
                    "role": if m.role == "assistant" { "model" } else { "user" },
                    "parts": [{ "text": m.content }],
                })).collect::<Vec<_>>(),
                "generationConfig": { "maxOutputTokens": max_tokens },
            });
            if let Some(sys) = system {
                body["system_instruction"] = json!({ "parts": [{ "text": sys }] });
            }
            http.post(url).header("x-goog-api-key", key).json(&body)
        }
        // Gemini Interactions: bitta xabar — oddiy matn; suhbat — oldingi qadamlar (`steps`) ro'yxati.
        // `Api-Revision` yuborilmaydi: `steps` sxemasi endi standart.
        Wire::Interactions => {
            let input = match messages {
                [only] => json!(only.content),
                _ => json!(messages.iter().map(|m| json!({
                    "type": if m.role == "assistant" { "model_output" } else { "user_input" },
                    "content": [{ "type": "text", "text": m.content }],
                })).collect::<Vec<_>>()),
            };
            let mut body = json!({ "model": model, "input": input, "generation_config": { "max_output_tokens": max_tokens } });
            if let Some(sys) = system {
                body["system_instruction"] = json!(sys);
            }
            http.post(url).header("x-goog-api-key", key).json(&body)
        }
        // OpenAI Responses API (Groq, OpenAI): `input` — xabarlar ro'yxati
        Wire::Responses => http
            .post(url)
            .bearer_auth(key)
            .json(&json!({ "model": model, "input": with_system(), "max_output_tokens": max_tokens })),
        // OpenAI chat/completions formati: openai, mistral, deepseek, groq
        Wire::Chat => {
            let limit = if provider == "openai" { "max_completion_tokens" } else { "max_tokens" };
            http.post(url).bearer_auth(key).json(&json!({ "model": model, limit: max_tokens, "messages": with_system() }))
        }
    };
    let req = if max_tokens > 1024 { req.timeout(std::time::Duration::from_secs(120)) } else { req };
    let res = req.send().await.map_err(|e| Error {
        kind: Failure::Network,
        status: None,
        detail: scrub(&e.without_url().to_string(), key),
    })?;
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(failure_from(status.as_u16(), &body, key));
    }
    let text = match w {
        Wire::Anthropic => join(body["content"].as_array().map(|a| {
            a.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>()
        })),
        Wire::Gemini => join(body["candidates"][0]["content"]["parts"].as_array().map(|a| {
            a.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>()
        })),
        // steps[] ichida "thought" ham bo'ladi — faqat "model_output" → "text"
        Wire::Interactions => join(body["steps"].as_array().map(|steps| {
            steps
                .iter()
                .filter(|st| st["type"] == "model_output")
                .flat_map(|st| st["content"].as_array().into_iter().flatten())
                .filter(|c| c["type"] == "text")
                .filter_map(|c| c["text"].as_str())
                .collect::<Vec<_>>()
        })),
        // output[] ichida "reasoning" ham bo'ladi — faqat "message" → "output_text"
        Wire::Responses => body["output_text"].as_str().map(str::to_string).or_else(|| {
            join(body["output"].as_array().map(|items| {
                items
                    .iter()
                    .filter(|i| i["type"] == "message")
                    .flat_map(|i| i["content"].as_array().into_iter().flatten())
                    .filter(|c| c["type"] == "output_text")
                    .filter_map(|c| c["text"].as_str())
                    .collect::<Vec<_>>()
            }))
        }),
        Wire::Chat => body["choices"][0]["message"]["content"].as_str().map(str::to_string),
    };
    match text.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        Some(t) => Ok(t),
        None => {
            // Sababi: masalan Gemini fikrlashga butun limitni sarflasa `finish_reason: "length"` bo'ladi
            let finish = body["choices"][0]["finish_reason"].as_str().or_else(|| body["status"].as_str());
            let detail = match finish {
                Some(f) => format!("model matn qaytarmadi (sabab: {})", sanitize(f)),
                None => "bo'sh javob".to_string(),
            };
            Err(Error { kind: Failure::Provider, status: Some(status.as_u16()), detail })
        }
    }
}

/// Provayder xato javobini (HTTP holat + tana) provayderga bog'liq bo'lmagan [`Error`] ga keltiradi
fn failure_from(status: u16, body: &Value, key: &str) -> Error {
    let detail = error_text(body);
    let lower = detail.to_ascii_lowercase();
    let kind = match status {
        401 | 403 => Failure::InvalidKey,
        // Hisobda mablag' yo'q (OpenAI `insufficient_quota`): kutish yordam bermaydi — provayder sababi ko'rsatiladi
        429 if quota_exhausted(body) => Failure::Provider,
        429 => Failure::RateLimited,
        404 => Failure::ModelNotFound,
        408 | 500 | 502 | 503 | 504 => Failure::Unavailable,
        // Gemini noto'g'ri kalitga 400 qaytaradi ("API key not valid", API_KEY_INVALID)
        400 if lower.contains("api key") || lower.contains("authorization header") || body.to_string().contains("API_KEY_INVALID") => {
            Failure::InvalidKey
        }
        _ => Failure::Provider,
    };
    Error { kind, status: Some(status), detail: scrub(&detail, key) }
}

// ───────────────────────── Agent: vositalar bilan suhbat (tool-calling) ─────────────────────────

/// Gemini'ning OpenAI-mos manzili (agent uchun: u yerda vositalar oddiy `chat/completions` formatida)
const GEMINI_OPENAI: &str = "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions";

/// LLM'ga beriladigan vosita (funksiya) tavsifi; `parameters` — JSON Schema
#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

/// LLM so'ragan vosita chaqiruvi
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
    /// Provayderning qo'shimcha maydoni (`extra_content`): Gemini 3 "thought_signature" ni shu yerda yuboradi va keyingi so'rovda qaytarishni talab qiladi
    pub extra: Option<Value>,
}

/// Agent suhbatidagi bitta qadam
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    User(String),
    Assistant { text: Option<String>, calls: Vec<ToolCall> },
    Tool { call_id: String, content: String },
}

/// Model javobi: matn va/yoki vosita chaqiruvlari
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub text: Option<String>,
    pub calls: Vec<ToolCall>,
}

/// Agent shu provayder/manzil bilan ishlay oladimi — qaysi manzilga murojaat qilish kerakligi. `None` — qo'llanmaydi
/// (hozircha faqat OpenAI uslubidagi `chat/completions`: OpenAI, Groq, Mistral, DeepSeek va Gemini'ning OpenAI-mos manzili).
pub fn agent_url(provider: &str, custom: Option<&str>, model: &str) -> Option<String> {
    let url = endpoint_url(provider, custom, model);
    match wire(provider, &url) {
        Wire::Chat => Some(url),
        Wire::Gemini | Wire::Interactions => Some(GEMINI_OPENAI.to_string()),
        // Responses API (Groq, OpenAI) — shu provayderning oddiy chat/completions manzili
        Wire::Responses => {
            let base = url.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
            Some(format!("{}/chat/completions", base.strip_suffix("/responses").unwrap_or(base)))
        }
        Wire::Anthropic => None,
    }
}

/// Signature saqlanmagan eski/yo'qolgan chaqiruvlar uchun Gemini'ning rasmiy "tekshirmasdan o'tkaz" qiymati
const GEMINI_SKIP_SIGNATURE: &str = "skip_thought_signature_validator";

fn step_json(st: &Step, gemini: bool) -> Value {
    match st {
        Step::User(t) => json!({ "role": "user", "content": t }),
        Step::Assistant { text, calls } => {
            let mut m = json!({ "role": "assistant", "content": text.clone().unwrap_or_default() });
            if !calls.is_empty() {
                m["tool_calls"] = json!(calls
                    .iter()
                    .map(|c| {
                        let mut j = json!({ "id": c.id, "type": "function", "function": { "name": c.name, "arguments": c.args.to_string() } });
                        match &c.extra {
                            Some(x) => j["extra_content"] = x.clone(),
                            None if gemini => j["extra_content"] = json!({ "google": { "thought_signature": GEMINI_SKIP_SIGNATURE } }),
                            None => {}
                        }
                        j
                    })
                    .collect::<Vec<_>>());
            }
            m
        }
        Step::Tool { call_id, content } => json!({ "role": "tool", "tool_call_id": call_id, "content": content }),
    }
}

/// Vositalar bilan bitta aylanish (OpenAI `chat/completions` formati). `url` — [`agent_url`] natijasi.
#[allow(clippy::too_many_arguments)]
pub async fn complete_tools(
    http: &Client,
    url: &str,
    provider: &str,
    key: &str,
    model: &str,
    system: &str,
    steps: &[Step],
    tools: &[ToolDef],
) -> Result<Turn, Error> {
    let mut msgs = vec![json!({ "role": "system", "content": system })];
    let gemini = url.contains("generativelanguage.googleapis.com");
    msgs.extend(steps.iter().map(|s| step_json(s, gemini)));
    let limit = if provider == "openai" { "max_completion_tokens" } else { "max_tokens" };
    let mut body = json!({ "model": model, limit: 2048, "messages": msgs });
    if !tools.is_empty() {
        body["tools"] = json!(tools
            .iter()
            .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.parameters } }))
            .collect::<Vec<_>>());
    }
    let res = http.post(url).bearer_auth(key).json(&body).send().await.map_err(|e| Error {
        kind: Failure::Network,
        status: None,
        detail: scrub(&e.without_url().to_string(), key),
    })?;
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(failure_from(status.as_u16(), &body, key));
    }
    // Ba'zi provayderlar javobni massivga o'raydi
    let msg = &body["choices"][0]["message"];
    let text = msg["content"].as_str().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let calls: Vec<ToolCall> = msg["tool_calls"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, c)| {
            let name = c["function"]["name"].as_str()?.to_string();
            // `arguments` — JSON matni (ba'zilari obyektning o'zini qaytaradi); buzuq bo'lsa bo'sh obyekt
            let args = match &c["function"]["arguments"] {
                Value::String(a) => serde_json::from_str(a).unwrap_or_else(|_| json!({})),
                v @ Value::Object(_) => v.clone(),
                _ => json!({}),
            };
            let id = c["id"].as_str().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| format!("call_{i}"));
            let extra = c.get("extra_content").filter(|v| v.is_object()).cloned();
            Some(ToolCall { id, name, args, extra })
        })
        .collect();
    if text.is_none() && calls.is_empty() {
        let finish = body["choices"][0]["finish_reason"].as_str().map(sanitize).unwrap_or_else(|| "bo'sh javob".into());
        return Err(Error { kind: Failure::Provider, status: Some(status.as_u16()), detail: format!("model javob qaytarmadi ({finish})") });
    }
    Ok(Turn { text, calls })
}

/// Foydalanuvchi kiritgan manzilni saqlashdan oldin tekshiradi: https, domen nomi (IP emas), ichki nom emas.
pub fn validate_endpoint(raw: &str) -> Result<String, &'static str> {
    const BAD: &str = "Murojaat manzili noto'g'ri: https:// bilan boshlanadigan ochiq domen manzili bo'lishi kerak";
    let raw = raw.trim();
    if raw.len() > 300 || raw.chars().any(|c| c.is_whitespace() && c != ' ') {
        return Err(BAD);
    }
    // `{model}` — Gemini uslubidagi o'rin belgisi; tekshiruv uchun vaqtincha almashtiramiz
    let u = reqwest::Url::parse(&raw.replace("{model}", "model")).map_err(|_| BAD)?;
    let host = u.host_str().ok_or(BAD)?.to_ascii_lowercase();
    let internal = host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || !host.contains('.')
        || host.parse::<std::net::IpAddr>().is_ok()
        || host.starts_with('[');
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() || u.port().is_some_and(|p| p != 443) || internal {
        return Err(BAD);
    }
    Ok(raw.to_string())
}

fn is_public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1]))) // CGNAT
        }
        IpAddr::V6(v) => {
            if let Some(m) = v.to_ipv4_mapped() {
                return is_public(IpAddr::V4(m));
            }
            let seg0 = v.segments()[0];
            !(v.is_loopback() || v.is_unspecified() || v.is_multicast() || (seg0 & 0xfe00) == 0xfc00 || (seg0 & 0xffc0) == 0xfe80)
        }
    }
}

/// So'rovdan oldin: manzil domenini aniqlaydi va hammasi ochiq IP ekanini tekshiradi (ichki tarmoqqa so'rov yuborilmasin).
/// Tekshirilgan IP bilan bog'langan, qayta yo'naltirmaydigan klient qaytaradi (DNS almashtirib aldashning oldi olinadi).
pub async fn guarded_client(url: &str) -> Result<Client, Error> {
    let fail = |d: &str| Error { kind: Failure::Network, status: None, detail: d.to_string() };
    let u = reqwest::Url::parse(url).map_err(|_| fail("manzil noto'g'ri"))?;
    let host = u.host_str().ok_or_else(|| fail("manzil noto'g'ri"))?.to_string();
    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 443))
        .await
        .map_err(|_| fail("domen topilmadi"))?
        .collect();
    if addrs.is_empty() || addrs.iter().any(|a| !is_public(a.ip())) {
        return Err(fail("manzil ichki tarmoqqa ishora qiladi"));
    }
    Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .redirect(reqwest::redirect::Policy::none())
        .resolve(&host, addrs[0])
        .build()
        .map_err(|_| fail("klientni yaratib bo'lmadi"))
}

fn join(parts: Option<Vec<&str>>) -> Option<String> {
    parts.map(|p| p.join(""))
}

/// Provayder xato matni: OpenAI `{"error":{"message"}}`, Gemini'ning massivga o'ralgan `[{"error":{..}}]`,
/// `{"error":"matn"}`, `{"message"}`, `{"detail": "matn"}` / `{"detail":[{"msg"}]}` (Mistral)
fn error_text(body: &Value) -> String {
    let body = body.as_array().and_then(|a| a.first()).unwrap_or(body);
    let m = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str())
        .or_else(|| body["message"].as_str())
        .or_else(|| body["detail"].as_str())
        .or_else(|| body["detail"][0]["msg"].as_str())
        .unwrap_or("");
    sanitize(m)
}

fn quota_exhausted(body: &Value) -> bool {
    let body = body.as_array().and_then(|a| a.first()).unwrap_or(body);
    ["code", "type"].iter().any(|k| body["error"][k] == "insufficient_quota")
}

/// Provayder matni ishonchsiz: boshqaruv belgilari bo'shliqqa, kalitga o'xshash so'zlar `[redacted]`ga aylanadi, uzunligi cheklanadi
fn sanitize(msg: &str) -> String {
    let flat: String = msg.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let words: Vec<String> = flat
        .split_whitespace()
        .map(|w| {
            let t = w.trim_matches(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
            let secret = t.starts_with("AIza")
                || t.starts_with("sk-")
                || t.starts_with("gsk_")
                || (t.len() >= 32 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
            if secret { "[redacted]".to_string() } else { w.to_string() }
        })
        .collect();
    let joined = words.join(" ");
    if joined.chars().count() > 300 { format!("{}…", joined.chars().take(300).collect::<String>()) } else { joined }
}

/// Xato matnida kalit bo'lsa yashiradi (ba'zi provayderlar kalitni qaytaradi)
fn scrub(s: &str, key: &str) -> String {
    if key.is_empty() { s.to_string() } else { s.replace(key, "***") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::Request, http::StatusCode, routing::post};

    /// Soxta provayder: har so'rovni qabul qilib, berilgan status/javobni qaytaradi va olingan sarlavha/tanani yozib qo'yadi
    async fn mock(status: u16, reply: Value) -> (String, std::sync::Arc<std::sync::Mutex<Vec<(String, String, Value)>>>) {
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let s2 = seen.clone();
        let app = Router::new().fallback(post(move |req: Request| {
            let (s2, reply) = (s2.clone(), reply.clone());
            async move {
                let path = req.uri().path().to_string();
                let auth = ["authorization", "x-api-key", "x-goog-api-key"]
                    .iter()
                    .find_map(|h| req.headers().get(*h).map(|v| v.to_str().unwrap().to_string()))
                    .unwrap_or_default();
                let body: Value = serde_json::from_slice(&axum::body::to_bytes(req.into_body(), 1 << 20).await.unwrap()).unwrap();
                s2.lock().unwrap().push((path, auth, body));
                (StatusCode::from_u16(status).unwrap(), Json(reply))
            }
        }));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (format!("http://{addr}"), seen)
    }

    fn msgs() -> Vec<Msg> {
        vec![
            Msg { role: "user".into(), content: "salom".into() },
            Msg { role: "assistant".into(), content: "assalomu alaykum".into() },
            Msg { role: "user".into(), content: "2+2?".into() },
        ]
    }

    #[tokio::test]
    async fn each_provider_uses_its_own_wire_format() {
        let http = Client::new();
        let m = msgs();

        let (base, seen) = mock(200, json!({ "content": [{ "type": "text", "text": "to'rt" }] })).await;
        assert_eq!(complete(&http, &format!("{base}/v1/messages"), "anthropic", "KEY-A", "claude-x", &m).await.unwrap(), "to'rt");
        {
            let s = seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("/v1/messages", "KEY-A"));
            assert_eq!(s[0].2["model"], "claude-x");
            assert_eq!(s[0].2["messages"].as_array().unwrap().len(), 3);
        }

        let (base, seen) = mock(200, json!({ "candidates": [{ "content": { "parts": [{ "text": "4" }] } }] })).await;
        assert_eq!(complete(&http, &endpoint_url("gemini", Some(&format!("{base}/v1beta/models/{{model}}:generateContent")), "gem-1"), "gemini", "KEY-G", "gem-1", &m).await.unwrap(), "4");
        {
            let s = seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("/v1beta/models/gem-1:generateContent", "KEY-G"));
            assert_eq!(s[0].2["contents"][1]["role"], "model", "assistant → model");
        }

        for (p, limit) in [("openai", "max_completion_tokens"), ("mistral", "max_tokens"), ("deepseek", "max_tokens"), ("groq", "max_tokens")] {
            let (base, seen) = mock(200, json!({ "choices": [{ "message": { "content": "  4 " } }] })).await;
            assert_eq!(complete(&http, &format!("{base}/chat/completions"), p, "KEY-O", "m", &m).await.unwrap(), "4");
            let s = seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("/chat/completions", "Bearer KEY-O"));
            assert!(s[0].2.get(limit).is_some(), "{p}: {limit}");
        }
    }

    #[tokio::test]
    async fn failures_map_to_codes_and_hide_the_key() {
        let http = Client::new();
        let m = msgs();
        for (status, want) in [
            (401, Failure::InvalidKey),
            (403, Failure::InvalidKey),
            (429, Failure::RateLimited),
            (404, Failure::ModelNotFound),
            (500, Failure::Unavailable),
            (503, Failure::Unavailable),
            (418, Failure::Provider),
        ] {
            let (base, _) = mock(status, json!({ "error": { "message": "Incorrect API key SECRET-KEY-123" } })).await;
            let e = complete(&http, &format!("{base}/chat/completions"), "openai", "SECRET-KEY-123", "m", &m).await.unwrap_err();
            assert_eq!((e.kind, e.status), (want, Some(status)));
            assert!(!e.detail.contains("SECRET-KEY-123"), "{}", e.detail);
        }
        let (base, _) = mock(400, json!({ "error": { "status": "INVALID_ARGUMENT", "details": [{ "reason": "API_KEY_INVALID" }] } })).await;
        assert_eq!(complete(&http, &format!("{base}/x"), "gemini", "k", "m", &m).await.unwrap_err().kind, Failure::InvalidKey);
        // bo'sh javob
        let (base, _) = mock(200, json!({ "choices": [{ "message": { "content": "" } }] })).await;
        assert_eq!(complete(&http, &format!("{base}/chat/completions"), "mistral", "k", "m", &m).await.unwrap_err().kind, Failure::Provider);
        // ulanib bo'lmaydi
        assert_eq!(
            complete(&http, "http://127.0.0.1:1/chat/completions", "openai", "k", "m", &m).await.unwrap_err().kind,
            Failure::Network
        );
    }

    #[tokio::test]
    async fn responses_api_format_for_groq_style_url() {
        let http = Client::new();
        let m = msgs();
        // reasoning elementi o'tkazib yuboriladi, faqat message → output_text olinadi
        let reply = json!({ "output": [
            { "type": "reasoning", "content": [{ "type": "reasoning_text", "text": "o'ylayapman" }] },
            { "type": "message", "content": [{ "type": "output_text", "text": "Salom" }, { "type": "output_text", "text": "!" }] },
        ]});
        let (base, seen) = mock(200, reply).await;
        let url = format!("{base}/openai/v1/responses");
        assert_eq!(complete(&http, &url, "groq", "KEY-R", "openai/gpt-oss-20b", &m).await.unwrap(), "Salom!");
        {
            let s = seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("/openai/v1/responses", "Bearer KEY-R"));
            assert_eq!(s[0].2["model"], "openai/gpt-oss-20b");
            assert_eq!(s[0].2["input"].as_array().unwrap().len(), 3);
            assert!(s[0].2.get("messages").is_none());
        }
        // top-level output_text bo'lsa — o'sha
        let (base, _) = mock(200, json!({ "output_text": "tayyor" })).await;
        assert_eq!(complete(&http, &format!("{base}/v1/responses/"), "openai", "k", "m", &m).await.unwrap(), "tayyor");
        assert_eq!(wire("openai", "https://x.com/v1/responses?api=1"), Wire::Responses);
        assert_eq!(wire("openai", "https://x.com/v1/chat/completions"), Wire::Chat);
        assert_eq!(wire("anthropic", "https://x.com/responses"), Wire::Anthropic);
    }

    #[tokio::test]
    async fn gemini_interactions_format() {
        let http = Client::new();
        let reply = json!({ "id": "int_1", "status": "completed", "steps": [
            { "type": "thought", "summary": [{ "type": "text", "text": "o'ylash" }] },
            { "type": "model_output", "content": [{ "type": "text", "text": "Sun'iy intellekt " }, { "type": "text", "text": "ma'lumotdan o'rganadi." }] },
        ]});
        let (base, seen) = mock(200, reply.clone()).await;
        let url = format!("{base}/v1beta/interactions");
        // bitta xabar — oddiy matn
        let one = [Msg { role: "user".into(), content: "AI qanday ishlaydi?".into() }];
        assert_eq!(complete(&http, &url, "gemini", "KEY-G", "gemini-helium", &one).await.unwrap(), "Sun'iy intellekt ma'lumotdan o'rganadi.");
        {
            let s = seen.lock().unwrap();
            assert_eq!((s[0].0.as_str(), s[0].1.as_str()), ("/v1beta/interactions", "KEY-G"));
            assert_eq!(s[0].2["model"], "gemini-helium");
            assert_eq!(s[0].2["input"], "AI qanday ishlaydi?");
            assert_eq!(s[0].2["generation_config"]["max_output_tokens"], 1024);
            assert!(s[0].2.get("contents").is_none());
        }
        // suhbat — qadamlar ro'yxati
        let (base, seen) = mock(200, reply).await;
        complete(&http, &format!("{base}/v1beta/interactions"), "gemini", "k", "m", &msgs()).await.unwrap();
        let s = seen.lock().unwrap();
        let input = s[0].2["input"].as_array().unwrap();
        assert_eq!(input.len(), 3);
        assert_eq!((input[0]["type"].as_str(), input[1]["type"].as_str()), (Some("user_input"), Some("model_output")));
        assert_eq!(input[2]["content"][0]["text"], "2+2?");
        assert_eq!(wire("gemini", "https://x.com/v1beta/interactions?alt=1"), Wire::Interactions);
        assert_eq!(wire("gemini", "https://x.com/v1beta/models/m:generateContent"), Wire::Gemini);
    }

    #[tokio::test]
    async fn gemini_openai_compatible_default_and_error_shapes() {
        let http = Client::new();
        let m = msgs();
        // Gemini OpenAI-mos manzil: Bearer + chat/completions
        let (base, seen) = mock(200, json!({ "choices": [{ "message": { "content": "to'rt" } }] })).await;
        let url = format!("{base}/v1beta/openai/chat/completions");
        assert_eq!(complete(&http, &url, "gemini", "KEY-G", "gemini-3.5-flash-lite", &m).await.unwrap(), "to'rt");
        assert_eq!(seen.lock().unwrap()[0].1, "Bearer KEY-G");
        // Gemini noto'g'ri kalit: massivga o'ralgan xato, HTTP 400
        let (base, _) = mock(400, json!([{ "error": { "code": 400, "message": "API key not valid. Please pass a valid API key.", "status": "INVALID_ARGUMENT" } }])).await;
        let e = complete(&http, &format!("{base}/chat/completions"), "gemini", "KEY-12345678", "m", &m).await.unwrap_err();
        assert_eq!(e.kind, Failure::InvalidKey);
        assert!(e.detail.starts_with("API key not valid"), "{}", e.detail);
        // hisobda mablag' yo'q — "limit" emas, provayder sababi
        let (base, _) = mock(429, json!({ "error": { "code": "insufficient_quota", "message": "You exceeded your current quota" } })).await;
        let e = complete(&http, &format!("{base}/chat/completions"), "openai", "k", "m", &m).await.unwrap_err();
        assert_eq!((e.kind, e.detail.as_str()), (Failure::Provider, "You exceeded your current quota"));
        // bo'sh matn: finish_reason sabab sifatida
        let (base, _) = mock(200, json!({ "choices": [{ "message": { "content": "" }, "finish_reason": "length" }] })).await;
        let e = complete(&http, &format!("{base}/chat/completions"), "gemini", "k", "m", &m).await.unwrap_err();
        assert!(e.detail.contains("length"), "{}", e.detail);
        // matndagi kalitsimon so'zlar yashiriladi
        assert_eq!(sanitize("bad key AIzaSyDUMMY123 here"), "bad key [redacted] here");
    }

    #[tokio::test]
    async fn tool_calling_roundtrip() {
        let http = Client::new();
        let tools = vec![ToolDef { name: "find", description: "qidirish", parameters: json!({ "type": "object", "properties": {} }) }];
        let reply = json!({ "choices": [{ "message": { "content": null, "tool_calls": [
            { "id": "c1", "type": "function", "function": { "name": "find", "arguments": "{\"q\":\"ali\"}" } },
            { "type": "function", "function": { "name": "find", "arguments": "buzuq{" } }
        ] } }] });
        let (base, seen) = mock(200, reply).await;
        let steps = vec![
            Step::User("Ali kim?".into()),
            Step::Assistant { text: None, calls: vec![ToolCall { id: "p".into(), name: "find".into(), args: json!({ "q": "x" }), extra: None }] },
            Step::Tool { call_id: "p".into(), content: "[]".into() },
        ];
        let t = complete_tools(&http, &format!("{base}/chat/completions"), "groq", "KEY-T", "m", "tizim", &steps, &tools).await.unwrap();
        assert_eq!(t.text, None);
        assert_eq!(t.calls[0], ToolCall { id: "c1".into(), name: "find".into(), args: json!({ "q": "ali" }), extra: None });
        assert_eq!((t.calls[1].id.as_str(), &t.calls[1].args), ("call_1", &json!({})), "buzuq argument bo'sh obyekt, id yo'q — tartib raqami");
        {
            let s = seen.lock().unwrap();
            assert_eq!(s[0].1, "Bearer KEY-T");
            let m = s[0].2["messages"].as_array().unwrap();
            assert_eq!(m[0]["role"], "system");
            assert_eq!(m[2]["tool_calls"][0]["function"]["arguments"], "{\"q\":\"x\"}", "argument JSON matni");
            assert_eq!((m[3]["role"].as_str(), m[3]["tool_call_id"].as_str()), (Some("tool"), Some("p")));
            assert_eq!(s[0].2["tools"][0]["function"]["name"], "find");
        }

        // matnli javob
        let (base, _) = mock(200, json!({ "choices": [{ "message": { "content": " tayyor " } }] })).await;
        let t = complete_tools(&http, &format!("{base}/chat/completions"), "groq", "K", "m", "s", &steps, &tools).await.unwrap();
        assert_eq!((t.text.as_deref(), t.calls.len()), (Some("tayyor"), 0));
        // xato kodlari oddiy yo'l bilan bir xil
        let (base, _) = mock(401, json!({ "error": { "message": "bad" } })).await;
        let e = complete_tools(&http, &format!("{base}/chat/completions"), "groq", "K", "m", "s", &steps, &tools).await.unwrap_err();
        assert_eq!(e.kind, Failure::InvalidKey);
    }

    #[test]
    fn gemini_thought_signature_is_echoed_or_skipped() {
        let sig = json!({ "google": { "thought_signature": "ABC" } });
        let with = Step::Assistant { text: None, calls: vec![ToolCall { id: "a".into(), name: "f".into(), args: json!({}), extra: Some(sig.clone()) }] };
        let without = Step::Assistant { text: None, calls: vec![ToolCall { id: "b".into(), name: "f".into(), args: json!({}), extra: None }] };
        // kelgan signature aynan qaytariladi (Gemini ham, boshqasi ham)
        assert_eq!(step_json(&with, true)["tool_calls"][0]["extra_content"], sig);
        assert_eq!(step_json(&with, false)["tool_calls"][0]["extra_content"], sig);
        // yo'q bo'lsa: faqat Gemini'ga "tekshirmasdan o'tkaz" qiymati
        assert_eq!(step_json(&without, true)["tool_calls"][0]["extra_content"]["google"]["thought_signature"], GEMINI_SKIP_SIGNATURE);
        assert!(step_json(&without, false)["tool_calls"][0].get("extra_content").is_none());
    }

    #[tokio::test]
    async fn tool_call_extra_content_is_captured() {
        let reply = json!({ "choices": [{ "message": { "content": null, "tool_calls": [
            { "id": "g1", "type": "function", "extra_content": { "google": { "thought_signature": "SIG" } }, "function": { "name": "find", "arguments": "{}" } }
        ] } }] });
        let (base, _) = mock(200, reply).await;
        let t = complete_tools(&Client::new(), &format!("{base}/chat/completions"), "gemini", "K", "m", "s", &[Step::User("x".into())], &[]).await.unwrap();
        assert_eq!(t.calls[0].extra, Some(json!({ "google": { "thought_signature": "SIG" } })));
    }

    #[test]
    fn agent_url_picks_openai_style_endpoints() {
        let groq = agent_url("groq", None, "m").unwrap();
        assert!(groq.ends_with("/chat/completions") && !groq.contains("/responses"), "{groq}");
        assert_eq!(agent_url("gemini", None, "g").as_deref(), Some(GEMINI_OPENAI));
        assert_eq!(agent_url("gemini", Some("https://x.example/v1/interactions"), "g").as_deref(), Some(GEMINI_OPENAI));
        assert!(agent_url("anthropic", None, "c").is_none(), "Anthropic hozircha agent uchun emas");
    }

    #[tokio::test]
    async fn system_instruction_goes_to_each_providers_own_field() {
        let http = Client::new();
        let m = msgs();
        let sys = "QOIDALAR";
        let cases = [
            ("anthropic", "/v1/messages", json!({ "content": [{ "type": "text", "text": "ok" }] })),
            ("gemini", "/v1beta/models/x:generateContent", json!({ "candidates": [{ "content": { "parts": [{ "text": "ok" }] } }] })),
            ("gemini", "/v1beta/interactions", json!({ "steps": [{ "type": "model_output", "content": [{ "type": "text", "text": "ok" }] }] })),
            ("groq", "/openai/v1/responses", json!({ "output_text": "ok" })),
            ("mistral", "/v1/chat/completions", json!({ "choices": [{ "message": { "content": "ok" } }] })),
        ];
        for (prov, path, reply) in cases {
            let (base, seen) = mock(200, reply).await;
            assert_eq!(complete_with(&http, &format!("{base}{path}"), prov, "KEY-12345678", "m", Some(sys), &m).await.unwrap(), "ok");
            let body = seen.lock().unwrap()[0].2.clone();
            let text = body.to_string();
            assert!(text.contains(sys), "{prov} {path}: {text}");
            match (prov, path) {
                ("anthropic", _) => assert_eq!(body["system"], sys),
                ("gemini", p) if p.ends_with("interactions") => assert_eq!(body["system_instruction"], sys),
                ("gemini", _) => assert_eq!(body["system_instruction"]["parts"][0]["text"], sys),
                _ => {
                    let list = body["messages"].as_array().or(body["input"].as_array()).unwrap();
                    assert_eq!((list[0]["role"].as_str(), list[0]["content"].as_str()), (Some("system"), Some(sys)));
                    assert_eq!(list.len(), 4, "system + 3 ta xabar");
                }
            }
        }
    }

    #[test]
    fn endpoint_defaults_and_validation() {
        assert_eq!(endpoint_url("groq", None, "m"), "https://api.groq.com/openai/v1/responses");
        assert_eq!(endpoint_url("groq", Some("  "), "m"), "https://api.groq.com/openai/v1/responses");
        assert_eq!(
            endpoint_url("gemini", None, "gemini-3.5-flash-lite"),
            "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
        );
        assert_eq!(wire("gemini", &endpoint_url("gemini", None, "m")), Wire::Chat);
        assert_eq!(
            endpoint_url("gemini", Some("https://g.example.com/v1beta/models/{model}:generateContent"), "m-1"),
            "https://g.example.com/v1beta/models/m-1:generateContent"
        );
        assert_eq!(endpoint_url("openai", Some("https://proxy.example.com/v1/chat/completions"), "m"), "https://proxy.example.com/v1/chat/completions");
        for ok in ["https://api.groq.com/openai/v1/responses", "https://x.example.com/v1/models/{model}:generateContent", " https://api.example.com/v1/chat/completions "] {
            assert!(validate_endpoint(ok).is_ok(), "{ok}");
        }
        for bad in [
            "http://api.groq.com/v1/responses",
            "ftp://api.groq.com",
            "https://localhost/v1",
            "https://127.0.0.1/v1",
            "https://[::1]/v1",
            "https://10.0.0.5/v1",
            "https://intranet/v1",
            "https://svc.internal/v1",
            "https://user:pw@api.groq.com/v1",
            "https://api.groq.com:8443/v1",
            "api.groq.com/v1",
            "",
        ] {
            assert!(validate_endpoint(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn private_addresses_are_not_public() {
        for ip in ["127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "::1", "fc00::1", "fe80::1", "::ffff:127.0.0.1"] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "104.18.0.1", "2606:4700::1"] {
            assert!(is_public(ip.parse().unwrap()), "{ip}");
        }
    }
}
