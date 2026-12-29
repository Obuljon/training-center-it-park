//! AI provayderlarining API kalitlari (Sozlamalar → API kalitlar).
//!
//! Bir egasida bir provayderdan bir nechta nomli kalit bo'lishi mumkin; har provayderda bittasi `is_default`.
//! Faqat owner va admin. Admin o'z tenant'ining kalitlarini, owner — umumiy (`tenant_id IS NULL`) kalitlarni boshqaradi.
//! Kalit hech qachon qaytarilmaydi: faqat nomi va oxirgi 4 belgisi.

use axum::{
    Json,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    domain::llm::{self, Msg},
    error::{AppError, AppResult},
    modules::audit,
    secrets::{self, PROVIDERS},
    state::AppState,
};

const MANAGERS: &[Role] = &[Role::Owner, Role::Admin];
const MAX_KEYS: i64 = 20;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct KeyRow {
    pub id: Uuid,
    pub provider: String,
    pub label: String,
    pub hint: String,
    pub is_default: bool,
    pub is_free: bool,
    /// Landing chatbot shu kalit bilan javob beradi (butun tizimda bittagina kalit)
    pub use_for_chat: bool,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct KeyCreate {
    pub provider: String,
    pub label: String,
    pub key: String,
    /// Bepul tarif kaliti (faqat belgi)
    #[serde(default)]
    pub is_free: bool,
    /// To'liq murojaat manzili (https://...). Bo'sh — provayderning standarti
    pub endpoint: Option<String>,
    /// Standart model. Bo'sh — provayderning standarti
    pub model: Option<String>,
}

#[derive(Deserialize, Default)]
pub struct KeyPatch {
    pub label: Option<String>,
    /// Yangi kalit (almashtirish)
    pub key: Option<String>,
    /// `true` — shu provayderning default kaliti qilish
    pub is_default: Option<bool>,
    pub is_free: Option<bool>,
    /// Bo'sh qator — standartga qaytarish
    pub endpoint: Option<String>,
    pub model: Option<String>,
    /// `true` — landing chatbot shu kalit bilan javob beradi
    pub use_for_chat: Option<bool>,
}

const COLS: &str = "id, provider, label, hint, is_default, is_free, use_for_chat, endpoint, model, created_at, updated_at";

fn check_provider(p: &str) -> AppResult<&'static str> {
    PROVIDERS
        .iter()
        .copied()
        .find(|x| *x == p)
        .ok_or_else(|| AppError::bad("Noma'lum kalit turi"))
}

fn check_label(l: &str) -> AppResult<String> {
    let l = l.trim();
    if l.is_empty() || l.chars().count() > 40 || l.chars().any(|c| c.is_control()) {
        return Err(AppError::bad("Kalit nomini kiriting (40 belgigacha)"));
    }
    Ok(l.to_string())
}

fn check_key(k: &str) -> AppResult<(&str, String)> {
    let k = k.trim();
    if k.is_empty() {
        return Err(AppError::bad("API kalitni kiriting"));
    }
    if k.len() < 8 || k.len() > 512 || k.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad("API kalit noto'g'ri: 8–512 belgi, bo'shliqsiz bo'lishi kerak"));
    }
    let hint: String = k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    Ok((k, hint))
}

/// Bo'sh → `None`; aks holda https domen manzili bo'lishi shart
fn norm_endpoint(e: Option<&str>) -> AppResult<Option<String>> {
    match e.map(str::trim).filter(|e| !e.is_empty()) {
        None => Ok(None),
        Some(e) => llm::validate_endpoint(e).map(Some).map_err(|_| {
            AppError::bad("Murojaat manzili noto'g'ri: https:// bilan boshlanadigan ochiq domen manzili bo'lishi kerak")
        }),
    }
}

fn valid_model(m: &str) -> bool {
    m.len() <= 80 && m.chars().all(|c| c.is_ascii_alphanumeric() || "._:/-".contains(c))
}

/// Bo'sh → `None`; aks holda model nomi to'g'ri bo'lishi shart
fn norm_model(m: Option<&str>) -> AppResult<Option<String>> {
    match m.map(str::trim).filter(|m| !m.is_empty()) {
        None => Ok(None),
        Some(m) if valid_model(m) => Ok(Some(m.to_string())),
        Some(_) => Err(AppError::bad("Model nomi noto'g'ri")),
    }
}

/// Kalit boshqa provayderniki ekani prefiksdan aniq bo'lsa — rad etadi
fn check_provider_match(provider: &str, key: &str) -> AppResult<()> {
    match secrets::guess_provider(key) {
        Some(g) if g != provider => {
            Err(AppError::bad("Kalit boshqa provayderga tegishli ko'rinadi (gsk_ — Groq, sk-ant- — Anthropic, AIza — Gemini). Provayderni tekshiring"))
        }
        _ => Ok(()),
    }
}

fn map_label_conflict(e: sqlx::Error) -> AppError {
    match e {
        sqlx::Error::Database(d) if d.is_unique_violation() => AppError::Conflict("Bu nomli kalit allaqachon bor".into()),
        e => e.into(),
    }
}

pub async fn list(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<Vec<KeyRow>>> {
    user.require(MANAGERS)?;
    Ok(Json(
        sqlx::query_as(&format!(
            "SELECT {COLS} FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1 ORDER BY priority, created_at, id"
        ))
        .bind(user.scope())
        .fetch_all(&st.db)
        .await?,
    ))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Move {
    Top,
    Up,
    Down,
}

#[derive(Deserialize)]
pub struct MoveReq {
    pub to: Move,
}

/// Kalitning navbatdagi o'rnini o'zgartiradi (o'z doirasi ichida)
pub async fn reorder(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>, Json(r): Json<MoveReq>) -> AppResult<Json<Vec<KeyRow>>> {
    user.require(MANAGERS)?;
    let mut tx = st.db.begin().await?;
    let mut ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1 ORDER BY priority, created_at, id FOR UPDATE",
    )
    .bind(user.scope())
    .fetch_all(&mut *tx)
    .await?;
    let from = ids.iter().position(|x| *x == id).ok_or(AppError::NotFound("Kalit"))?;
    let to = match r.to {
        Move::Top => 0,
        Move::Up => from.saturating_sub(1),
        Move::Down => (from + 1).min(ids.len() - 1),
    };
    let moved = ids.remove(from);
    ids.insert(to, moved);
    for (n, key) in ids.iter().enumerate() {
        sqlx::query("UPDATE api_keys SET priority = $2 WHERE id = $1").bind(key).bind(n as i32 + 1).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    list(user, State(st)).await
}

pub async fn create(user: AuthUser, State(st): State<AppState>, Json(r): Json<KeyCreate>) -> AppResult<Json<KeyRow>> {
    user.require(MANAGERS)?;
    let provider = check_provider(&r.provider)?;
    let label = check_label(&r.label)?;
    let (key, hint) = check_key(&r.key)?;
    check_provider_match(provider, key)?;
    let endpoint = norm_endpoint(r.endpoint.as_deref())?;
    let model = norm_model(r.model.as_deref())?;
    let secret = secrets::encrypt(&st.cfg.secrets_key, provider, key)?;
    let mut tx = st.db.begin().await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1")
        .bind(user.scope())
        .fetch_one(&mut *tx)
        .await?;
    if count >= MAX_KEYS {
        return Err(AppError::Conflict("Kalitlar soni chegaraga yetdi (20 ta)".into()));
    }
    // Provayderdagi birinchi kalit avtomatik default bo'ladi
    let row: KeyRow = sqlx::query_as(&format!(
        "INSERT INTO api_keys (tenant_id, provider, label, secret, hint, is_default, is_free, updated_by, endpoint, model, priority)
         VALUES ($1, $2, $3, $4, $5,
                 NOT EXISTS (SELECT 1 FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1 AND provider = $2), $6, $7, $8, $9,
                 (SELECT COALESCE(MAX(priority), 0) + 1 FROM api_keys WHERE tenant_id IS NOT DISTINCT FROM $1))
         RETURNING {COLS}"
    ))
    .bind(user.scope())
    .bind(provider)
    .bind(&label)
    .bind(secret)
    .bind(&hint)
    .bind(r.is_free)
    .bind(user.id)
    .bind(&endpoint)
    .bind(&model)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_label_conflict)?;
    audit::log(
        &mut *tx,
        user.id,
        "create",
        "api_key",
        row.id,
        json!({ "provider": provider, "label": label, "is_free": r.is_free, "endpoint": endpoint, "model": model }),
    ).await;
    tx.commit().await?;
    Ok(Json(row))
}

pub async fn update(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(r): Json<KeyPatch>,
) -> AppResult<Json<KeyRow>> {
    user.require(MANAGERS)?;
    let mut tx = st.db.begin().await?;
    let cur: Option<(String,)> =
        sqlx::query_as("SELECT provider FROM api_keys WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2 FOR UPDATE")
            .bind(id)
            .bind(user.scope())
            .fetch_optional(&mut *tx)
            .await?;
    let Some((provider,)) = cur else {
        return Err(AppError::NotFound("Kalit"));
    };
    if let Some(l) = &r.label {
        sqlx::query("UPDATE api_keys SET label = $2, updated_at = now(), updated_by = $3 WHERE id = $1")
            .bind(id)
            .bind(check_label(l)?)
            .bind(user.id)
            .execute(&mut *tx)
            .await
            .map_err(map_label_conflict)?;
    }
    if let Some(k) = &r.key {
        let (key, hint) = check_key(k)?;
        check_provider_match(&provider, key)?;
        let secret = secrets::encrypt(&st.cfg.secrets_key, &provider, key)?;
        sqlx::query("UPDATE api_keys SET secret = $2, hint = $3, updated_at = now(), updated_by = $4 WHERE id = $1")
            .bind(id)
            .bind(secret)
            .bind(hint)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
    }
    if r.endpoint.is_some() || r.model.is_some() {
        if let Some(e) = &r.endpoint {
            sqlx::query("UPDATE api_keys SET endpoint = $2, updated_at = now(), updated_by = $3 WHERE id = $1")
                .bind(id)
                .bind(norm_endpoint(Some(e))?)
                .bind(user.id)
                .execute(&mut *tx)
                .await?;
        }
        if let Some(m) = &r.model {
            sqlx::query("UPDATE api_keys SET model = $2, updated_at = now(), updated_by = $3 WHERE id = $1")
                .bind(id)
                .bind(norm_model(Some(m))?)
                .bind(user.id)
                .execute(&mut *tx)
                .await?;
        }
    }
    if let Some(v) = r.use_for_chat {
        if v {
            // Landing chati bitta: boshqa egasining kalitini faqat o'sha egasi yoki owner almashtira oladi
            let taken: Option<(Option<Uuid>,)> =
                sqlx::query_as("SELECT tenant_id FROM api_keys WHERE use_for_chat AND id <> $1")
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if let Some((owner_tenant,)) = taken
                && user.scope().is_some()
                && owner_tenant != user.scope()
            {
                return Err(AppError::Conflict(
                    "Chatbot boshqa egasining kaliti bilan sozlangan: uni faqat o'sha egasi yoki owner almashtira oladi".into(),
                ));
            }
            sqlx::query("UPDATE api_keys SET use_for_chat = FALSE WHERE use_for_chat AND id <> $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("UPDATE api_keys SET use_for_chat = $2, updated_at = now(), updated_by = $3 WHERE id = $1")
            .bind(id)
            .bind(v)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some(f) = r.is_free {
        sqlx::query("UPDATE api_keys SET is_free = $2, updated_at = now(), updated_by = $3 WHERE id = $1")
            .bind(id)
            .bind(f)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
    }
    if r.is_default == Some(true) {
        sqlx::query(
            "UPDATE api_keys SET is_default = FALSE WHERE provider = $1 AND is_default AND id <> $2
             AND tenant_id IS NOT DISTINCT FROM $3",
        )
        .bind(&provider)
        .bind(id)
        .bind(user.scope())
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE api_keys SET is_default = TRUE WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    // Audit'ga kalit emas, faqat nima o'zgargani
    audit::log(
        &mut *tx,
        user.id,
        "update",
        "api_key",
        id,
        json!({ "label": r.label, "key_replaced": r.key.is_some(), "is_default": r.is_default, "is_free": r.is_free, "endpoint": r.endpoint, "model": r.model, "use_for_chat": r.use_for_chat }),
    )
    .await;
    let row = sqlx::query_as(&format!("SELECT {COLS} FROM api_keys WHERE id = $1"))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(row))
}

pub async fn remove(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<Json<serde_json::Value>> {
    user.require(MANAGERS)?;
    let mut tx = st.db.begin().await?;
    let gone: Option<(String, bool)> = sqlx::query_as(
        "DELETE FROM api_keys WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2 RETURNING provider, is_default",
    )
    .bind(id)
    .bind(user.scope())
    .fetch_optional(&mut *tx)
    .await?;
    if let Some((provider, was_default)) = gone {
        // Default o'chsa — shu provayderdagi eng yangi kalit default bo'ladi
        if was_default {
            sqlx::query(
                "UPDATE api_keys SET is_default = TRUE WHERE id = (
                     SELECT id FROM api_keys WHERE provider = $1 AND tenant_id IS NOT DISTINCT FROM $2
                     ORDER BY updated_at DESC LIMIT 1)",
            )
            .bind(&provider)
            .bind(user.scope())
            .execute(&mut *tx)
            .await?;
        }
        audit::log(&mut *tx, user.id, "delete", "api_key", id, json!({ "provider": provider })).await;
    }
    tx.commit().await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct ChatMsg {
    pub role: String,
    pub content: String,
}

#[derive(Deserialize)]
pub struct ChatTest {
    pub messages: Vec<ChatMsg>,
    /// Bo'sh bo'lsa — provayderning standart modeli
    pub model: Option<String>,
}

#[derive(Serialize)]
pub struct ChatResult {
    pub ok: bool,
    pub reply: Option<String>,
    /// `invalid_key`, `rate_limited`, `model_not_found`, `network`, `provider_error`
    pub error: Option<&'static str>,
    pub http_status: Option<u16>,
    /// Provayderning o'z xato matni (kalit yashirilgan)
    pub detail: Option<String>,
    pub model: String,
    /// So'rov yuborilgan manzil (kalitsiz)
    pub url: String,
    pub ms: u64,
}

/// provider, secret, endpoint, model
type KeyChatRow = (String, Vec<u8>, Option<String>, Option<String>);

const MAX_CHAT_MSGS: usize = 30;
const MAX_CHAT_CHARS: usize = 4000;

/// Saqlangan kalit ishlayaptimi — shu kalit bilan provayderga haqiqiy so'rov yuboradi.
/// Provayder xatosi (noto'g'ri kalit, limit...) 200 bilan `ok: false` va kod ko'rinishida qaytadi.
pub async fn chat_test(
    user: AuthUser,
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
    Json(r): Json<ChatTest>,
) -> AppResult<Json<ChatResult>> {
    user.require(MANAGERS)?;
    if r.messages.is_empty()
        || r.messages.len() > MAX_CHAT_MSGS
        || r.messages.last().map(|m| m.role.as_str()) != Some("user")
        || r.messages.iter().any(|m| {
            !matches!(m.role.as_str(), "user" | "assistant")
                || m.content.trim().is_empty()
                || m.content.chars().count() > MAX_CHAT_CHARS
        })
    {
        return Err(AppError::bad("Xabar noto'g'ri: 1–30 ta, har biri 4000 belgigacha, oxirgisi sizdan"));
    }
    let row: Option<KeyChatRow> =
        sqlx::query_as("SELECT provider, secret, endpoint, model FROM api_keys WHERE id = $1 AND tenant_id IS NOT DISTINCT FROM $2")
            .bind(id)
            .bind(user.scope())
            .fetch_optional(&st.db)
            .await?;
    let Some((provider, secret, endpoint, saved_model)) = row else {
        return Err(AppError::NotFound("Kalit"));
    };
    // Model: chatdagi maydon → kalitda saqlangani → provayderning standarti
    let model = norm_model(r.model.as_deref())?
        .or(saved_model)
        .unwrap_or_else(|| llm::default_model(&provider).to_string());
    let url = llm::endpoint_url(&provider, endpoint.as_deref(), &model);
    let key = secrets::decrypt(&st.cfg.secrets_key, &provider, &secret)
        .map_err(|_| AppError::Conflict("Kalitni ochib bo'lmadi: uni qayta qo'shing".into()))?;
    let msgs: Vec<Msg> = r.messages.into_iter().map(|m| Msg { role: m.role, content: m.content }).collect();
    let started = std::time::Instant::now();
    let res = match llm::guarded_client(&url).await {
        Ok(http) => llm::complete(&http, &url, &provider, &key, &model, &msgs).await,
        Err(e) => Err(e),
    };
    let ms = started.elapsed().as_millis() as u64;
    // Audit'ga faqat natija (matn ham, kalit ham emas)
    audit::log(
        &st.db,
        user.id,
        "test",
        "api_key",
        id,
        json!({ "model": model, "url": url, "ok": res.is_ok(), "error": res.as_ref().err().map(|e| e.kind.code()) }),
    )
    .await;
    Ok(Json(match res {
        Ok(reply) => ChatResult { ok: true, reply: Some(reply), error: None, http_status: None, detail: None, model, url, ms },
        Err(e) => ChatResult {
            ok: false,
            reply: None,
            error: Some(e.kind.code()),
            http_status: e.status,
            detail: Some(e.detail).filter(|d| !d.is_empty()),
            model,
            url,
            ms,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{person, person_in};

    fn input(provider: &str, label: &str, key: &str) -> Json<KeyCreate> {
        Json(KeyCreate { provider: provider.into(), label: label.into(), key: key.into(), is_free: false, endpoint: None, model: None })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn many_named_keys_encrypted_scoped_and_masked(pool: sqlx::PgPool) {
        let st = AppState::for_test(pool.clone());
        let owner = person(&pool, Role::Owner, "own").await;
        let a1 = person_in(&pool, Role::Admin, "adm1", None).await;
        let a2 = person_in(&pool, Role::Admin, "adm2", None).await;
        let mgr = person_in(&pool, Role::Manager, "mgr1", a1.tenant).await;
        let s = || State(st.clone());

        assert!(matches!(list(mgr.clone(), s()).await, Err(AppError::Forbidden)));
        let one = Json(ChatTest { messages: vec![ChatMsg { role: "user".into(), content: "hi".into() }], model: None });
        assert!(matches!(chat_test(mgr, s(), Path(Uuid::nil()), one).await, Err(AppError::Forbidden)));
        assert!(create(a1.clone(), s(), input("anthropic", "A", "qisqa")).await.is_err());
        assert!(create(a1.clone(), s(), input("azure_speech", "A", "sk-ant-abcdef12")).await.is_err());
        assert!(create(a1.clone(), s(), input("anthropic", "  ", "sk-ant-abcdef12")).await.is_err());

        // bir provayderdan bir nechta kalit
        let k1 = create(a1.clone(), s(), input("anthropic", "Asosiy", "sk-ant-secret-1111")).await.unwrap().0;
        let k2 = create(a1.clone(), s(), input("anthropic", "Agent-sotuv", "sk-ant-secret-2222")).await.unwrap().0;
        let o1 = create(a1.clone(), s(), input("openai", "GPT", "sk-openai-3333")).await.unwrap().0;
        assert!(k1.is_default && !k2.is_default && o1.is_default, "birinchisi default");
        assert!(matches!(
            create(a1.clone(), s(), input("openai", "asosiy", "sk-openai-4444")).await,
            Err(AppError::Conflict(_))
        ), "nom takrorlanmaydi (katta-kichik harfsiz)");

        // bazada ochiq matn yo'q, javobda kalit yo'q
        let raw: Vec<Vec<u8>> = sqlx::query_scalar("SELECT secret FROM api_keys").fetch_all(&pool).await.unwrap();
        assert!(raw.iter().all(|r| !String::from_utf8_lossy(r).contains("sk-")));
        let l1 = list(a1.clone(), s()).await.unwrap().0;
        assert_eq!(l1.len(), 3);
        assert!(!serde_json::to_string(&l1).unwrap().contains("secret"));
        assert_eq!(l1.iter().find(|k| k.id == k2.id).unwrap().hint, "2222");

        // default almashtirish va resolve
        assert_eq!(secrets::resolve(&st, a1.tenant, "anthropic").await.unwrap().key, "sk-ant-secret-1111");
        let k2 = update(a1.clone(), s(), Path(k2.id), Json(KeyPatch { label: None, key: None, is_default: Some(true), is_free: None, endpoint: None, model: None, use_for_chat: None }))
            .await.unwrap().0;
        assert!(k2.is_default);
        assert_eq!(secrets::resolve(&st, a1.tenant, "anthropic").await.unwrap().key, "sk-ant-secret-2222");
        let defaults: i64 = sqlx::query_scalar("SELECT count(*) FROM api_keys WHERE provider='anthropic' AND is_default")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(defaults, 1);

        // almashtirish va nomini o'zgartirish
        let k2 = update(a1.clone(), s(), Path(k2.id), Json(KeyPatch {
            label: Some("Sotuv agenti".into()), key: Some("sk-ant-secret-5555".into()), is_default: None, is_free: None, endpoint: None, model: None, use_for_chat: None })).await.unwrap().0;
        assert_eq!((k2.label.as_str(), k2.hint.as_str()), ("Sotuv agenti", "5555"));
        assert_eq!(secrets::resolve(&st, a1.tenant, "anthropic").await.unwrap().key, "sk-ant-secret-5555");

        // bepul belgisi: yaratishda va keyin o'zgartirishda saqlanadi
        let free = create(a1.clone(), s(), Json(KeyCreate {
            provider: "gemini".into(), label: "Gemini bepul".into(), key: "AIza-free-key-7777".into(), is_free: true, endpoint: None, model: None,
        })).await.unwrap().0;
        assert!(free.is_free && !k2.is_free);
        let free = update(a1.clone(), s(), Path(free.id), Json(KeyPatch {
            label: None, key: None, is_default: None, is_free: Some(false), endpoint: None, model: None, use_for_chat: None })).await.unwrap().0;
        assert!(!free.is_free);
        // kalit boshqa provayderniki (prefiks): rad etiladi, to'g'risi qabul qilinadi
        for (prov, k) in [("openai", "gsk_abcdefgh1234"), ("groq", "sk-ant-abcdefgh12"), ("anthropic", "AIzaSyabcdefgh12")] {
            assert!(matches!(create(a1.clone(), s(), input(prov, "Adashgan", k)).await, Err(AppError::BadRequest(_))), "{prov}");
        }
        assert!(matches!(
            update(a1.clone(), s(), Path(free.id), Json(KeyPatch { label: None, key: Some("gsk_abcdefgh1234".into()), is_default: None, is_free: None, endpoint: None, model: None, use_for_chat: None })).await,
            Err(AppError::BadRequest(_))
        ), "gemini kaliti o'rniga gsk_");
        // murojaat manzili va model: kalit bilan birga saqlanadi, noto'g'ri manzil rad etiladi, bo'sh qator — tozalash
        let with = |e: &str, m: &str| Json(KeyCreate {
            provider: "groq".into(), label: "Groq2".into(), key: "gsk_abcdefgh1234".into(), is_free: true,
            endpoint: Some(e.into()), model: Some(m.into()),
        });
        for e in ["http://api.groq.com/x", "https://127.0.0.1/x", "https://localhost/x", "api.groq.com"] {
            assert!(matches!(create(a1.clone(), s(), with(e, "m")).await, Err(AppError::BadRequest(_))), "{e}");
        }
        assert!(matches!(create(a1.clone(), s(), with("https://api.groq.com/x", "a b")).await, Err(AppError::BadRequest(_))));
        let g = create(a1.clone(), s(), with("  https://api.groq.com/openai/v1/responses ", "openai/gpt-oss-20b")).await.unwrap().0;
        assert_eq!(g.endpoint.as_deref(), Some("https://api.groq.com/openai/v1/responses"));
        assert_eq!(g.model.as_deref(), Some("openai/gpt-oss-20b"));
        assert!(!serde_json::to_string(&list(a1.clone(), s()).await.unwrap().0).unwrap().contains("gsk_abcdefgh1234"));
        let g = update(a1.clone(), s(), Path(g.id), Json(KeyPatch {
            label: None, key: None, is_default: None, is_free: None, endpoint: Some("".into()), model: Some("llama-x".into()), use_for_chat: None })).await.unwrap().0;
        assert_eq!((g.endpoint, g.model.as_deref()), (None, Some("llama-x")));
        sqlx::query("DELETE FROM api_keys WHERE id = $1").bind(g.id).execute(&pool).await.unwrap();
        let groq = create(a1.clone(), s(), input("groq", "Groq", "gsk_abcdefgh1234")).await.unwrap().0;
        sqlx::query("DELETE FROM api_keys WHERE id = $1").bind(groq.id).execute(&pool).await.unwrap();

        // sinov chati: noto'g'ri xabar, begona kalit va ruxsatsiz rol
        let bad_chat = |m: Vec<(&str, &str)>| {
            Json(ChatTest { messages: m.into_iter().map(|(r, c)| ChatMsg { role: r.into(), content: c.into() }).collect(), model: None })
        };
        for m in [vec![], vec![("assistant", "x")], vec![("user", "  ")], vec![("system", "x"), ("user", "y")]] {
            assert!(matches!(chat_test(a1.clone(), s(), Path(free.id), bad_chat(m)).await, Err(AppError::BadRequest(_))));
        }
        let m = Json(ChatTest { messages: vec![ChatMsg { role: "user".into(), content: "hi".into() }], model: Some("a b".into()) });
        assert!(matches!(chat_test(a1.clone(), s(), Path(free.id), m).await, Err(AppError::BadRequest(_))));
        let ok = || bad_chat(vec![("user", "hi")]);
        assert!(matches!(chat_test(a2.clone(), s(), Path(free.id), ok()).await, Err(AppError::NotFound(_))), "begona kalit");
        assert!(matches!(chat_test(owner.clone(), s(), Path(free.id), ok()).await, Err(AppError::NotFound(_))));
        sqlx::query("DELETE FROM api_keys WHERE id = $1").bind(free.id).execute(&pool).await.unwrap();

        // boshqa admin va owner ko'rmaydi, o'zgartira/o'chira olmaydi
        for u in [a2.clone(), owner.clone()] {
            assert!(list(u, s()).await.unwrap().0.is_empty());
        }
        assert!(matches!(
            update(a2.clone(), s(), Path(k1.id), Json(KeyPatch { label: Some("x".into()), key: None, is_default: None, is_free: None, endpoint: None, model: None, use_for_chat: None })).await,
            Err(AppError::NotFound(_))
        ));
        let _ = remove(a2.clone(), s(), Path(k1.id)).await.unwrap();
        assert_eq!(list(a1.clone(), s()).await.unwrap().0.len(), 3);

        // owner'ning umumiy kaliti zaxira
        assert!(secrets::resolve(&st, a2.tenant, "anthropic").await.is_none());
        let _ = create(owner.clone(), s(), input("anthropic", "Umumiy", "owner-global-key")).await.unwrap();
        assert_eq!(secrets::resolve(&st, a2.tenant, "anthropic").await.unwrap().key, "owner-global-key");
        assert_eq!(secrets::resolve(&st, a1.tenant, "anthropic").await.unwrap().key, "sk-ant-secret-5555");

        // default o'chsa — qolgani default bo'ladi
        let _ = remove(a1.clone(), s(), Path(k2.id)).await.unwrap();
        let left = secrets::resolve(&st, a1.tenant, "anthropic").await.unwrap();
        assert_eq!(left.key, "sk-ant-secret-1111");
        let l = list(a1, s()).await.unwrap().0;
        assert!(l.iter().find(|k| k.id == k1.id).unwrap().is_default);
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;
    use crate::test_support as ts;

    #[sqlx::test(migrations = "../../migrations")]
    async fn keys_move_within_own_scope(db: sqlx::PgPool) {
        let admin = ts::person(&db, crate::auth::Role::Admin, "adm1").await;
        let other = ts::person(&db, crate::auth::Role::Admin, "adm2").await;
        let mut ids = Vec::new();
        for (n, label) in ["a", "b", "c"].iter().enumerate() {
            let id: Uuid = sqlx::query_scalar(
                "INSERT INTO api_keys (tenant_id, provider, label, secret, hint, priority) VALUES ($1, 'groq', $2, 'x', '1234', $3) RETURNING id",
            )
            .bind(admin.id)
            .bind(label)
            .bind(n as i32 + 1)
            .fetch_one(&db)
            .await
            .unwrap();
            ids.push(id);
        }
        let st = State(AppState::for_test_with(db, crate::config::Config::for_test()));
        let move_to = |id: Uuid, to: Move| reorder(admin.clone(), st.clone(), Path(id), Json(MoveReq { to }));
        let labels = |v: Json<Vec<KeyRow>>| v.0.into_iter().map(|k| k.label).collect::<Vec<_>>();
        assert_eq!(labels(move_to(ids[2], Move::Top).await.unwrap()), ["c", "a", "b"]);
        assert_eq!(labels(move_to(ids[2], Move::Down).await.unwrap()), ["a", "c", "b"]);
        assert_eq!(labels(move_to(ids[0], Move::Up).await.unwrap()), ["a", "c", "b"], "birinchisi yuqoriga chiqmaydi");
        assert!(reorder(other.clone(), st.clone(), Path(ids[0]), Json(MoveReq { to: Move::Top })).await.is_err(), "begona kalit");
    }
}
