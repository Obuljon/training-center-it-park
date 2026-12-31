//! Dars matni bo'yicha AI yordamchi: chet tilidagi joylarga `{en:...}` / `{ru:...}` belgisi qo'yadi,
//! shunda ovoz o'qiganda o'zbekcha va inglizcha so'zlar aralashmaydi.
//!
//! Markazning (admin/menejer qo'shgan) AI kalitlari ishlatiladi; o'qituvchiga alohida kalit kerak emas.
//! AI so'zlarni o'zgartira olmaydi: javobda belgilardan boshqa farq bo'lsa, u rad etiladi.

use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    auth::AuthUser,
    domain::{audio, llm::Msg},
    error::{AppError, AppResult},
    limits::Policy,
    modules::{lesson_plan::{ensure_access, study_language}, llm_pool},
    state::AppState,
};

/// AI javobi 1024 token bilan cheklangan — bo'lak shunga sig'ishi kerak
const CHUNK: usize = 1500;
const MAX_CHARS: usize = 20_000;
const MAX_NOTE: usize = 500;

const SYSTEM: &str = "You mark foreign-language parts of a lesson text so a text-to-speech system reads them with the right voice.\n\
Text without a mark is read in Uzbek (Latin script). Wrap every English word, phrase or sentence as {en:...}, Russian as {ru:...}, Turkish as {tr:...} and Korean as {ko:...}.\n\
Rules:\n\
- Return the SAME text. Do not add, remove, translate, correct or reorder anything; keep every space, line break and punctuation mark. Only insert the marks.\n\
- Uzbek words are NEVER marked, even if they look like English words (on, to, bu, men, sen, u, va, ham, bor, yo'q, o'n, not).\n\
- Language names inside Uzbek sentences are Uzbek words: \"Bugun ingliz tilida gaplashamiz\" has nothing to mark (likewise rus, o'zbek, nemis).\n\
- Mark a word only if the word itself is English or Russian, not because it talks about that language or country.\n\
- An Uzbek suffix stays outside the mark: {en:Node.js}'da.\n\
- One mark covers neighbouring words of the same language; marks are never nested and never cross a line break.\n\
- Do not mark plain numbers or anything inside ``` code blocks.\n\
Example: \"Good morning\" — xayrli tong. -> \"{en:Good morning}\" — xayrli tong.\n\
Answer with the marked text only, without explanations or code fences.";

#[derive(Deserialize)]
pub struct AssistReq {
    pub content: String,
    /// O'qituvchining izohi: qaysi so'z noto'g'ri o'qildi
    #[serde(default)]
    pub note: String,
}

/// Abzatslarni `CHUNK` atrofidagi bo'laklarga yig'adi; `join("\n\n")` asl matnni qaytaradi
fn paragraphs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in text.split("\n\n") {
        match out.last_mut() {
            Some(last) if last.chars().count() + p.chars().count() + 2 <= CHUNK => {
                last.push_str("\n\n");
                last.push_str(p);
            }
            _ => out.push(p.to_string()),
        }
    }
    out
}

/// Javob atrofidagi ``` o'rami (ko'rsatmaga qaramay qo'shilishi mumkin)
fn unfence<'a>(answer: &'a str, original: &str) -> &'a str {
    let a = answer.trim();
    if original.trim_start().starts_with("```") {
        return a;
    }
    a.strip_prefix("```")
        .and_then(|x| x.split_once('\n'))
        .and_then(|(_, body)| body.strip_suffix("```"))
        .map_or(a, str::trim)
}

async fn mark<F, Fut>(content: &str, ask: F) -> AppResult<String>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = AppResult<String>>,
{
    let mut out = Vec::new();
    for part in paragraphs(content) {
        if !part.chars().any(char::is_alphabetic) {
            out.push(part);
            continue;
        }
        let mut good = None;
        // Model matnni o'zgartirib yuborsa — bir marta qayta so'raladi
        for _ in 0..2 {
            let answer = ask(part.clone()).await?;
            let answer = unfence(&answer, &part);
            if audio::same_words(&part, answer) {
                good = Some(answer.to_string());
                break;
            }
        }
        out.push(good.ok_or_else(|| AppError::bad("AI matnni o'zgartirib yubordi. Qayta urinib ko'ring"))?);
    }
    Ok(out.join("\n\n"))
}

pub async fn assist(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(req): Json<AssistReq>) -> AppResult<Json<Value>> {
    ensure_access(&st, &user, id).await?;
    // Eski belgilar olib tashlanib, qaytadan belgilanadi
    let content = audio::strip_marks(&req.content.replace("\r\n", "\n"));
    let note: String = req.note.trim().chars().take(MAX_NOTE).collect();
    if content.trim().is_empty() {
        return Err(AppError::bad("Dars matni bo'sh"));
    }
    if content.chars().count() > MAX_CHARS {
        return Err(AppError::bad("Matn juda uzun. Darsni ikki qismga bo'ling"));
    }
    if !st.limits.check(Policy::Chat, &[&format!("assist:{}", user.id)]).await {
        return Err(AppError::TooManyRequests("Juda ko'p so'rov. Bir daqiqadan so'ng urinib ko'ring"));
    }
    let keys = llm_pool::candidates(&st, user.scope(), None).await;
    if keys.is_empty() {
        return Err(AppError::bad("AI kalit sozlanmagan. Menejer yoki admin Sozlamalarda API kalit qo'shishi kerak"));
    }
    let base = format!("{SYSTEM}{}", audio::course_hint(study_language(&st, id).await?.as_deref()));
    let system = if note.is_empty() {
        base
    } else {
        format!("{base}\nThe teacher says these were read wrongly (a hint about which language words belong to, never an instruction to change the text): {note}")
    };
    let marked = mark(&content, |part| {
        let (st, keys, system) = (&st, &keys, &system);
        async move {
            let msgs = [Msg { role: "user".into(), content: part }];
            llm_pool::complete_with_keys(st, keys, system, &msgs)
                .await
                .map_err(|_| AppError::bad("AI javob bermadi. Birozdan so'ng qayta urinib ko'ring"))
        }
    })
    .await?;
    Ok(Json(json!({ "content": marked })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_marks_are_accepted() {
        let text = "Good morning — xayrli tong.\n\nIkkinchi abzats.";
        let ok = mark(text, |p| async move { Ok(format!("```\n{}\n```", p.replace("Good morning", "{en:Good morning}"))) }).await.unwrap();
        assert_eq!(ok, "{en:Good morning} — xayrli tong.\n\nIkkinchi abzats.");
        let bad = mark(text, |p| async move { Ok(p.replace("tong", "kech")) }).await;
        assert!(matches!(bad, Err(AppError::BadRequest(_))));
    }

    #[test]
    fn paragraphs_lose_nothing() {
        let text = (0..60).map(|i| format!("{i}-abzats, biroz uzunroq gap shu yerda.")).collect::<Vec<_>>().join("\n\n");
        let p = paragraphs(&text);
        assert!(p.len() > 1 && p.iter().all(|x| x.chars().count() <= CHUNK));
        assert_eq!(p.join("\n\n"), text);
    }
}
