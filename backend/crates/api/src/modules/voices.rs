//! Dars audiosi ovozlari: har bir admin (biznes) har til uchun ovozni o'zi tanlaydi.
//!
//! Tanlov audio hash'iga qo'shiladi (`domain::voices::Voices::signature`): ovoz almashsa, eski audiolar
//! "eskirgan" bo'ladi va qayta yaratiladi; standart ovozlarda hash o'zgarmaydi.

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    domain::voices::{self, CATALOG, LANGS, Voice, Voices},
    error::{AppError, AppResult},
    modules::audit,
    state::AppState,
};

/// Biznesning (tenant) amaldagi ovozlari; `None` — owner'ning o'zi
pub async fn for_tenant(st: &AppState, tenant: Option<Uuid>) -> AppResult<Voices> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT lang, voice FROM tts_voices WHERE tenant_id IS NOT DISTINCT FROM $1")
            .bind(tenant)
            .fetch_all(&st.db)
            .await?;
    Ok(Voices::from_rows(&rows))
}

/// Guruh tegishli biznesning ovozlari
pub async fn for_group(st: &AppState, group_id: Uuid) -> AppResult<Voices> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT v.lang, v.voice FROM tts_voices v
         WHERE v.tenant_id IS NOT DISTINCT FROM (SELECT tenant_id FROM groups WHERE id = $1)",
    )
    .bind(group_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Voices::from_rows(&rows))
}

#[derive(Serialize)]
pub struct VoiceSettings {
    pub catalog: &'static [Voice],
    pub selected: Voices,
    pub defaults: Voices,
}

fn manage(user: &AuthUser) -> AppResult<()> {
    user.require(&[Role::Owner, Role::Admin])
}

pub async fn get(user: AuthUser, State(st): State<AppState>) -> AppResult<Json<VoiceSettings>> {
    manage(&user)?;
    Ok(Json(VoiceSettings { catalog: CATALOG, selected: for_tenant(&st, user.scope()).await?, defaults: Voices::default() }))
}

#[derive(Deserialize)]
pub struct VoicesInput {
    pub uz: Option<String>,
    pub en: Option<String>,
    pub ru: Option<String>,
    pub tr: Option<String>,
    pub ko: Option<String>,
}

pub async fn put(user: AuthUser, State(st): State<AppState>, Json(req): Json<VoicesInput>) -> AppResult<Json<VoiceSettings>> {
    manage(&user)?;
    let wanted = [("uz", req.uz), ("en", req.en), ("ru", req.ru), ("tr", req.tr), ("ko", req.ko)];
    for (lang, voice) in &wanted {
        if let Some(v) = voice
            && !voices::is_valid(lang, v)
        {
            return Err(AppError::bad("Bu ovoz ro'yxatda yo'q yoki tilga mos kelmaydi"));
        }
    }
    let mut tx = st.db.begin().await?;
    for (lang, voice) in &wanted {
        let Some(v) = voice else { continue };
        sqlx::query(
            "INSERT INTO tts_voices (tenant_id, lang, voice, updated_by) VALUES ($1, $2, $3, $4)
             ON CONFLICT (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), lang)
             DO UPDATE SET voice = $3, updated_by = $4, updated_at = now()",
        )
        .bind(user.scope())
        .bind(lang)
        .bind(v)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }
    audit::log(&mut *tx, user.id, "update", "tts_voices", user.scope().unwrap_or(user.id), json!(wanted.iter().cloned().collect::<std::collections::HashMap<_, _>>())).await;
    tx.commit().await?;
    get(user, State(st)).await
}

#[derive(Deserialize)]
pub struct SampleReq {
    pub lang: String,
    pub voice: String,
}

/// Ovozni tinglab ko'rish: ovoz servisidan qisqa mp3 namuna
pub async fn sample(user: AuthUser, State(st): State<AppState>, Json(req): Json<SampleReq>) -> AppResult<Response> {
    manage(&user)?;
    if !LANGS.contains(&req.lang.as_str()) || !voices::is_valid(&req.lang, &req.voice) {
        return Err(AppError::bad("Bu ovoz ro'yxatda yo'q yoki tilga mos kelmaydi"));
    }
    let mut rq = st
        .http
        .post(format!("{}/sample", st.cfg.audio.tts_url))
        .timeout(std::time::Duration::from_secs(45))
        .json(&json!({ "lang": req.lang, "voice": req.voice }));
    if let Some(t) = &st.cfg.audio.tts_token {
        rq = rq.header("X-TTS-Token", t);
    }
    let res = rq
        .send()
        .await
        .map_err(|_| AppError::Conflict("Ovoz servisi javob bermayapti — keyinroq urinib ko'ring".into()))?;
    if !res.status().is_success() {
        tracing::warn!(status = %res.status(), "ovoz namunasi yaratilmadi");
        return Err(AppError::Conflict("Ovoz namunasini yaratib bo'lmadi — keyinroq urinib ko'ring".into()));
    }
    let bytes = res.bytes().await.map_err(|_| AppError::Conflict("Ovoz namunasini yaratib bo'lmadi — keyinroq urinib ko'ring".into()))?;
    let mut out = (StatusCode::OK, bytes).into_response();
    let h = out.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/mpeg"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(out)
}
