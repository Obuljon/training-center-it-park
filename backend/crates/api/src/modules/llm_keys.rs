//! AI kalitlarni bazadan (yoki `.env` dan) o'qib, LLM bilan gaplashishga tayyor holga keltirish.
//! Agent, landing chat, davomat ishlari va audio tahlili shu yerdan oladi; navbat — `llm_pool`.

use uuid::Uuid;

use crate::{domain::llm, state::AppState};

/// provider, secret, endpoint, model, label
type ChatKeyRow = (Uuid, String, Vec<u8>, Option<String>, Option<String>, String);

/// Chatbot javob beradigan AI: saqlangan kalit (panelda "Chatbot uchun" tanlangan) yoki `.env` dagi Anthropic kaliti.
#[derive(Clone)]
pub struct ChatLlm {
    /// Saqlangan kalit id'si (`.env` kaliti uchun — yo'q)
    pub id: Option<Uuid>,
    /// `secrets::PROVIDERS` dagi nom
    pub provider: &'static str,
    pub key: String,
    pub endpoint: Option<String>,
    pub model: String,
    /// Panelda ko'rinadigan kalit nomi (`.env` kaliti uchun — `.env`)
    pub label: String,
}

/// Saqlangan kalit qatoridan LLM sozlamasi: kalit ochiladi, model bo'sh bo'lsa provayderning standarti olinadi
fn llm_from_row(st: &AppState, (id, provider, secret, endpoint, model, label): ChatKeyRow) -> Option<ChatLlm> {
    let provider = crate::secrets::PROVIDERS.iter().copied().find(|p| *p == provider)?;
    match crate::secrets::decrypt(&st.cfg.secrets_key, provider, &secret) {
        Ok(key) => {
            let model = model.unwrap_or_else(|| {
                if provider == crate::secrets::ANTHROPIC {
                    st.cfg.chat.model.clone()
                } else {
                    llm::default_model(provider).to_string()
                }
            });
            Some(ChatLlm { id: Some(id), provider, key, endpoint, model, label })
        }
        Err(e) => {
            tracing::warn!(error = %e, "kalit ochilmadi");
            None
        }
    }
}

/// Doiraning hamma kaliti (admin markazi yoki `None` — owner'ning umumiy kalitlari)
pub async fn scope_llms(st: &AppState, scope: Option<Uuid>) -> Vec<ChatLlm> {
    let rows: Vec<ChatKeyRow> = sqlx::query_as(
        "SELECT id, provider, secret, endpoint, model, label FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1
         ORDER BY priority, created_at, id",
    )
    .bind(scope)
    .fetch_all(&st.db)
    .await
    .unwrap_or_default();
    rows.into_iter().filter_map(|r| llm_from_row(st, r)).collect()
}

/// Chatbot qaysi AI bilan javob beradi: 1) panelda "Chatbot uchun" tanlangan kalit (owner yoki admin tanlaydi, tizimda bitta),
/// 2) owner'ning umumiy Anthropic kaliti, 3) `.env` dagi `ANTHROPIC_API_KEY` (`CHAT_PROVIDER=anthropic`).
/// Landing chati ommaviy va tenant'ga bog'lanmagan, shuning uchun tanlanmagan admin kalitlari bu yerda ishlatilmaydi.
pub async fn chat_llm(st: &AppState) -> Option<ChatLlm> {
    let row: Option<ChatKeyRow> = sqlx::query_as(
        "SELECT id, provider, secret, endpoint, model, label FROM api_keys WHERE use_for_chat",
    )
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten();
    if let Some(row) = row {
        // Tanlangan kalit ochilmasa — FAQ'ga o'tamiz (jimgina boshqa kalitga emas: egasi bilmay qolmasin)
        return llm_from_row(st, row);
    }
    if let Some(r) = crate::secrets::resolve(st, None, crate::secrets::ANTHROPIC).await {
        return Some(ChatLlm {
            id: None,
            provider: crate::secrets::ANTHROPIC,
            key: r.key,
            endpoint: None,
            model: st.cfg.chat.model.clone(),
            label: "Anthropic".into(),
        });
    }
    st.cfg.chat.llm_enabled().then(|| st.cfg.chat.anthropic_api_key.clone()).flatten().map(|key| ChatLlm {
        id: None,
        provider: crate::secrets::ANTHROPIC,
        key,
        endpoint: None,
        model: st.cfg.chat.model.clone(),
        label: ".env".into(),
    })
}
