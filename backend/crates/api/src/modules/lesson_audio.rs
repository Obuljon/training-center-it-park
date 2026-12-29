//! Dars audiosi: matnni bir marta ovozga aylantirib, hamma tinglaydigan tayyor fayl va so'z vaqtlarini saqlaydi.
//!
//! Oqim: o'qituvchi/xodim "Audio yaratish"ni bosadi → qator `queued` bo'ladi → fon vazifasi AI orqali matndagi
//! ingliz/rus atamalarni aniqlaydi, ovoz servisi (`tts/`) uni bitta mp3 va so'z vaqtlariga aylantiradi → `ready`.
//! Tinglash AI ham, ovoz servisi ham ishlatmaydi: faqat tayyor faylni oladi. Audio matn mazmuniga (`text_hash`)
//! bog'langan: matn o'zgarsa eskirgan hisoblanadi, o'zgarmasa (hatto boshqa guruhda bo'lsa ham) qayta yaratilmaydi.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    auth::{AuthUser, Role},
    domain::{
        audio::{self, ANALYST_SYSTEM, Analysis},
        voices::Voices,
        llm::{self, Failure, Msg},
    },
    error::{AppError, AppResult},
    modules::{audit, llm_keys, lesson_plan, llm_pool, voices},
    state::AppState,
    storage::Space,
};

// ---------------------------------------------------------------- ruxsat

/// Tinglash huquqi: guruhni boshqara oladiganlar (xodim, guruh o'qituvchisi) va guruhning faol o'quvchisi
async fn ensure_listen(st: &AppState, user: &AuthUser, group_id: Uuid) -> AppResult<()> {
    if user.role != Role::Student {
        return lesson_plan::ensure_access(st, user, group_id).await;
    }
    crate::tenant::ensure_group(st, user, group_id).await?;
    let enrolled: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM enrollments WHERE group_id = $1 AND student_id = $2 AND status = 'active')",
    )
    .bind(group_id)
    .bind(user.id)
    .fetch_one(&st.db)
    .await?;
    if enrolled { Ok(()) } else { Err(AppError::Forbidden) }
}

// ---------------------------------------------------------------- holat

#[derive(Debug, Serialize, PartialEq)]
pub struct ItemState {
    pub position: i32,
    /// none | queued | processing | ready | failed
    pub status: String,
    pub audio_id: Option<Uuid>,
    pub duration_ms: Option<i32>,
    /// Xato kodi (failed bo'lganda): llm_key | llm_limit | llm_busy | llm_other | tts_down | tts_failed | internal
    pub error: Option<String>,
    /// Sarlavha bilan birga o'qiladigan matn uzunligi (belgi)
    pub chars: usize,
    pub too_long: bool,
    pub empty: bool,
}

#[derive(Debug, Serialize)]
pub struct Overview {
    pub max_chars: usize,
    pub daily_limit: i64,
    pub used_today: i64,
    /// Chatbot uchun AI kalit tanlanganmi (audio uchun ham shu kalit ishlatiladi)
    pub ai_ready: bool,
    pub tts_ready: bool,
    pub items: Vec<ItemState>,
}

type AudioRow = (Uuid, String, String, Option<i32>, Option<String>); // id, hash, status, duration_ms, error
type PlanRow = (i32, String, String); // position, title, content

fn item_states(plan: &[PlanRow], rows: &[AudioRow], max_chars: usize, sig: Option<&str>) -> Vec<ItemState> {
    let by_hash: HashMap<&str, &AudioRow> = rows.iter().map(|r| (r.1.as_str(), r)).collect();
    plan.iter()
        .map(|(position, title, content)| {
            let chars = audio::prepare_text(title, content).chars().count();
            let row = by_hash.get(audio::content_hash_with(title, content, sig).as_str());
            ItemState {
                position: *position,
                status: row.map(|r| r.2.clone()).unwrap_or_else(|| "none".into()),
                audio_id: row.map(|r| r.0),
                duration_ms: row.and_then(|r| r.3),
                error: row.and_then(|r| r.4.clone()),
                chars,
                too_long: chars > max_chars,
                empty: content.trim().is_empty(),
            }
        })
        .collect()
}

async fn plan_rows(st: &AppState, group_id: Uuid) -> AppResult<Vec<PlanRow>> {
    Ok(sqlx::query_as("SELECT position, title, content FROM lesson_plan_items WHERE group_id = $1 ORDER BY position")
        .bind(group_id)
        .fetch_all(&st.db)
        .await?)
}

async fn used_today(st: &AppState, group_id: Uuid) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM lesson_audio a JOIN groups g ON g.id = a.group_id
         WHERE NOT a.reused AND (a.created_at AT TIME ZONE $3)::date = $2
           AND g.tenant_id IS NOT DISTINCT FROM (SELECT tenant_id FROM groups WHERE id = $1)",
    )
    .bind(group_id)
    .bind(st.today())
    .bind(st.cfg.timezone.name())
    .fetch_one(&st.db)
    .await?)
}

async fn tts_ready(st: &AppState) -> bool {
    let url = format!("{}/health", st.cfg.audio.tts_url);
    match st.http.get(url).timeout(std::time::Duration::from_millis(800)).send().await {
        Ok(r) => r.status().is_success(),
        Err(_) => false,
    }
}

async fn build_overview(st: &AppState, group_id: Uuid) -> AppResult<Overview> {
    let rows: Vec<AudioRow> =
        sqlx::query_as("SELECT id, text_hash, status, duration_ms, error FROM lesson_audio WHERE group_id = $1")
            .bind(group_id)
            .fetch_all(&st.db)
            .await?;
    Ok(Overview {
        max_chars: st.cfg.audio.max_chars,
        daily_limit: st.cfg.audio.daily_limit,
        used_today: used_today(st, group_id).await?,
        ai_ready: llm_keys::chat_llm(st).await.is_some(),
        tts_ready: tts_ready(st).await,
        items: item_states(
            &plan_rows(st, group_id).await?,
            &rows,
            st.cfg.audio.max_chars,
            voices::for_group(st, group_id).await?.signature().as_deref(),
        ),
    })
}

pub async fn overview(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Overview>> {
    ensure_listen(&st, &user, id).await?;
    Ok(Json(build_overview(&st, id).await?))
}

// ---------------------------------------------------------------- yaratishni boshlash

#[derive(Debug, PartialEq, Eq)]
pub enum Queued {
    /// Yangi vazifa: chaqiruvchi `spawn_job` qilishi kerak
    Started(Uuid),
    /// Allaqachon tayyor yoki jarayonda
    Existing,
    /// Boshqa guruhdagi tayyor audiodan nusxa olindi
    Reused,
}

/// Bitta darsning audiosini navbatga qo'yadi (yoki tayyorini qaytaradi). `ai_ready` — AI kalit borligi.
pub async fn queue_item(
    st: &AppState,
    user: &AuthUser,
    group_id: Uuid,
    item: &PlanRow,
    force: bool,
    ai_ready: bool,
) -> AppResult<Queued> {
    let (_, title, content) = item;
    if content.trim().is_empty() {
        return Err(AppError::bad("Dars matni bo'sh — avval matn kiriting"));
    }
    let text = audio::prepare_text(title, content);
    let chars = text.chars().count();
    if chars > st.cfg.audio.max_chars {
        return Err(AppError::bad(format!("Matn juda uzun (audio uchun {} belgigacha)", st.cfg.audio.max_chars)));
    }
    let hash = audio::content_hash_with(title, content, voices::for_group(st, group_id).await?.signature().as_deref());

    let mut tx = st.db.begin().await?;
    let existing: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, status FROM lesson_audio WHERE group_id = $1 AND text_hash = $2 FOR UPDATE")
            .bind(group_id)
            .bind(&hash)
            .fetch_optional(&mut *tx)
            .await?;
    match &existing {
        Some((_, s)) if s == "queued" || s == "processing" => return Ok(Queued::Existing),
        Some((_, s)) if s == "ready" && !force => return Ok(Queued::Existing),
        _ => {}
    }

    // Boshqa guruhda shu matnning tayyor audiosi bormi (fayl ham joyida)? Unda AI va ovoz servisi kerak emas.
    if !force && st.storage.exists(Space::Private, &audio_key(&hash)).await.map_err(storage_error)? {
        let src: Option<(i32, Value)> = sqlx::query_as(
            "SELECT duration_ms, timeline FROM lesson_audio WHERE text_hash = $1 AND status = 'ready' LIMIT 1",
        )
        .bind(&hash)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((dur, timeline)) = src {
            sqlx::query(
                "INSERT INTO lesson_audio (group_id, text_hash, chars, status, duration_ms, timeline, reused, requested_by)
                 VALUES ($1, $2, $3, 'ready', $4, $5, true, $6)
                 ON CONFLICT (group_id, text_hash) DO UPDATE
                   SET status = 'ready', duration_ms = $4, timeline = $5, error = NULL, input = NULL, updated_at = now()",
            )
            .bind(group_id)
            .bind(&hash)
            .bind(chars as i32)
            .bind(dur)
            .bind(timeline)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            return Ok(Queued::Reused);
        }
    }

    if !ai_ready {
        return Err(AppError::Conflict(
            "Audio uchun AI kalit kerak: Sozlamalar → API kalitlar bo'limida kalitni \"Chatbot uchun\" deb belgilang".into(),
        ));
    }
    let used = used_today(st, group_id).await?;
    if used >= st.cfg.audio.daily_limit {
        return Err(AppError::TooManyRequests("Bugungi audio yaratish limiti tugadi, ertaga qayta urinib ko'ring"));
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO lesson_audio (group_id, text_hash, chars, status, input, requested_by)
         VALUES ($1, $2, $3, 'queued', $4, $5)
         ON CONFLICT (group_id, text_hash) DO UPDATE
           SET status = 'queued', error = NULL, input = $4, reused = false, requested_by = $5, updated_at = now()
         RETURNING id",
    )
    .bind(group_id)
    .bind(&hash)
    .bind(chars as i32)
    .bind(&text)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    audit::log(&mut *tx, user.id, "queue", "lesson_audio", id, json!({ "group": group_id, "chars": chars })).await;
    tx.commit().await?;
    Ok(Queued::Started(id))
}

#[derive(Debug, Deserialize, Default)]
pub struct GenerateReq {
    /// Tayyor audioni ham qayta yaratish (yoki xato bilan tugaganini qayta urinish)
    #[serde(default)]
    pub force: bool,
}

pub async fn generate(
    user: AuthUser,
    State(st): State<AppState>,
    Path((id, position)): Path<(Uuid, i32)>,
    Json(req): Json<GenerateReq>,
) -> AppResult<Json<ItemState>> {
    lesson_plan::ensure_access(&st, &user, id).await?;
    let plan = plan_rows(&st, id).await?;
    let item = plan.iter().find(|p| p.0 == position).ok_or(AppError::NotFound("Dars"))?;
    let ai_ready = llm_keys::chat_llm(&st).await.is_some();
    if let Queued::Started(job) = queue_item(&st, &user, id, item, req.force, ai_ready).await? {
        spawn_job(st.clone(), job);
    }
    let rows: Vec<AudioRow> =
        sqlx::query_as("SELECT id, text_hash, status, duration_ms, error FROM lesson_audio WHERE group_id = $1")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let sig = voices::for_group(&st, id).await?.signature();
    Ok(Json(item_states(std::slice::from_ref(item), &rows, st.cfg.audio.max_chars, sig.as_deref()).remove(0)))
}

/// Xato bilan tugagan audioni o'quvchi shuncha daqiqadan keyingina qayta so'ray oladi (AI kvotasi behuda ketmasin)
const STUDENT_RETRY_MINUTES: i32 = 10;

/// «O'qib ber»: faol o'quvchi o'z darsining audiosi tayyor bo'lmasa navbatga qo'yadi.
/// Matnni faqat o'qituvchi yozadi; kunlik limit xodimlarniki bilan umumiy, qayta yaratish (`force`) yo'q.
pub async fn request_by_student(
    user: AuthUser,
    State(st): State<AppState>,
    Path((id, position)): Path<(Uuid, i32)>,
) -> AppResult<Json<ItemState>> {
    user.require(&[Role::Student])?;
    ensure_listen(&st, &user, id).await?;
    let plan = plan_rows(&st, id).await?;
    let item = plan.iter().find(|p| p.0 == position).ok_or(AppError::NotFound("Dars"))?;
    let sig = voices::for_group(&st, id).await?.signature();
    let failed_recently: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM lesson_audio WHERE group_id = $1 AND text_hash = $2 AND status = 'failed'
                        AND updated_at > now() - make_interval(mins => $3))",
    )
    .bind(id)
    .bind(audio::content_hash_with(&item.1, &item.2, sig.as_deref()))
    .bind(STUDENT_RETRY_MINUTES)
    .fetch_one(&st.db)
    .await?;
    if !failed_recently {
        let ai_ready = llm_keys::chat_llm(&st).await.is_some();
        match queue_item(&st, &user, id, item, false, ai_ready).await {
            Ok(Queued::Started(job)) => spawn_job(st.clone(), job),
            Ok(_) => {}
            // O'quvchiga sozlama tafsiloti emas, tushunarli xabar
            Err(AppError::Conflict(_)) => {
                return Err(AppError::Conflict("O'qib berish hozircha ishlamayapti, o'qituvchingizga ayting".into()));
            }
            Err(e) => return Err(e),
        }
    }
    let rows: Vec<AudioRow> =
        sqlx::query_as("SELECT id, text_hash, status, duration_ms, error FROM lesson_audio WHERE group_id = $1")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    Ok(Json(item_states(std::slice::from_ref(item), &rows, st.cfg.audio.max_chars, sig.as_deref()).remove(0)))
}

/// Audiosi yo'q (yoki xato bilan tugagan) hamma darslarni navbatga qo'yadi; limit/kalit tugasa to'xtaydi
pub async fn generate_all(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Overview>> {
    lesson_plan::ensure_access(&st, &user, id).await?;
    let ai_ready = llm_keys::chat_llm(&st).await.is_some();
    let existing: Vec<AudioRow> =
        sqlx::query_as("SELECT id, text_hash, status, duration_ms, error FROM lesson_audio WHERE group_id = $1")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let plan = plan_rows(&st, id).await?;
    let sig = voices::for_group(&st, id).await?.signature();
    let current = item_states(&plan, &existing, st.cfg.audio.max_chars, sig.as_deref());
    for (item, now) in plan.iter().zip(&current) {
        if now.empty || now.too_long || matches!(now.status.as_str(), "ready" | "queued" | "processing") {
            continue;
        }
        match queue_item(&st, &user, id, item, false, ai_ready).await {
            Ok(Queued::Started(job)) => spawn_job(st.clone(), job),
            Ok(_) => {}
            // limit yoki kalit yo'q — qolganlarini urinib ko'rmaymiz
            Err(AppError::TooManyRequests(_) | AppError::Conflict(_)) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(Json(build_overview(&st, id).await?))
}

// ---------------------------------------------------------------- fon vazifasi

/// AI'dan matn bo'lagini tahlil qilishni so'raydi (xom javob). Testda soxta.
pub trait Analyst {
    async fn analyse(&self, chunk: &str) -> Result<String, &'static str>;
}

struct LlmAnalyst<'a>(&'a AppState);

fn llm_error_code(e: &llm::Error) -> &'static str {
    match e.kind {
        Failure::InvalidKey | Failure::ModelNotFound => "llm_key",
        Failure::RateLimited => "llm_limit",
        Failure::Unavailable | Failure::Network => "llm_busy",
        Failure::Provider => "llm_other",
    }
}

impl Analyst for LlmAnalyst<'_> {
    async fn analyse(&self, chunk: &str) -> Result<String, &'static str> {
        let msgs = [Msg { role: "user".into(), content: chunk.to_string() }];
        llm_pool::complete(self.0, ANALYST_SYSTEM, &msgs).await.map_err(|e| llm_error_code(&e))
    }
}

/// Butun matnni bo'laklab AI'ga beradi va natijani birlashtiradi
pub async fn analyse_text<A: Analyst>(a: &A, text: &str) -> Result<Analysis, &'static str> {
    let mut parts = Vec::new();
    let mut last_err = None;
    for chunk in audio::chunks(text, audio::CHUNK_CHARS) {
        match a.analyse(&chunk).await {
            Ok(raw) => match audio::parse_analysis(&raw) {
                Some(an) => parts.push((chunk.chars().count(), an)),
                None => last_err = Some("llm_other"),
            },
            Err(code) => return Err(code),
        }
    }
    if parts.is_empty() {
        return Err(last_err.unwrap_or("llm_other"));
    }
    Ok(audio::merge(&parts, text))
}

async fn synthesize(st: &AppState, hash: &str, text: &str, an: &Analysis, voices: &Voices) -> Result<(i32, Value), &'static str> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(1200))
        .build()
        .map_err(|_| "internal")?;
    let others: Vec<Value> = an.others.iter().map(|o| json!({ "text": o.text, "lang": o.lang })).collect();
    let mut rq = client
        .post(format!("{}/synthesize", st.cfg.audio.tts_url))
        .json(&json!({
            "job": hash, "text": text, "main": an.main, "others": others,
            "voices": voices,
        }));
    if let Some(t) = &st.cfg.audio.tts_token {
        rq = rq.header("X-TTS-Token", t);
    }
    let res = rq.send().await.map_err(|e| if e.is_connect() || e.is_timeout() { "tts_down" } else { "tts_failed" })?;
    if !res.status().is_success() {
        tracing::warn!(status = %res.status(), "ovoz servisi xato qaytardi");
        return Err("tts_failed");
    }
    let v: Value = res.json().await.map_err(|_| "tts_failed")?;
    let dur = v["duration_ms"].as_i64().filter(|d| *d > 0 && *d < i32::MAX as i64).ok_or("tts_failed")? as i32;
    if !v["sentences"].is_array() || !store_rendered(st, hash).await? {
        return Err("tts_failed");
    }
    Ok((dur, json!({ "sentences": v["sentences"], "notes": v["notes"] })))
}

async fn fail(st: &AppState, id: Uuid, code: &str) {
    tracing::warn!(audio = %id, code, "audio yaratilmadi");
    let _ = sqlx::query("UPDATE lesson_audio SET status = 'failed', error = $2, input = NULL, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(code)
        .execute(&st.db)
        .await;
}

/// Bitta vazifani bajaradi (navbatdagi `queued` qator). Natija bazaga yoziladi, xato — `failed` + kod.
pub async fn run_job<A: Analyst>(st: &AppState, id: Uuid, analyst: &A) {
    let row: Option<(String, Option<String>, Uuid)> = sqlx::query_as(
        "UPDATE lesson_audio SET status = 'processing', error = NULL, updated_at = now()
         WHERE id = $1 AND status = 'queued' RETURNING text_hash, input, group_id",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten();
    let Some((hash, input, group_id)) = row else { return };
    let Some(text) = input else { return fail(st, id, "internal").await };
    let result = async {
        let chosen = voices::for_group(st, group_id).await.map_err(|_| "internal")?;
        // Belgilangan matnda tillar aniq: AI tahlili kerak emas (va adashmaydi)
        let (text, an) = if audio::has_marks(&text) {
            let text = match text.split_once("\n\n") {
                Some((title, body)) => format!("{}\n\n{body}", audio::mark_title(title, body)),
                None => text.clone(),
            };
            (text, Analysis { main: "uz".into(), others: vec![] })
        } else {
            let an = analyse_text(analyst, &text).await?;
            (text, an)
        };
        synthesize(st, &hash, &text, &an, &chosen).await
    }
    .await;
    match result {
        Ok((dur, timeline)) => {
            let _ = sqlx::query(
                "UPDATE lesson_audio SET status = 'ready', duration_ms = $2, timeline = $3, input = NULL, error = NULL, updated_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .bind(dur)
            .bind(timeline)
            .execute(&st.db)
            .await;
        }
        Err(code) => fail(st, id, code).await,
    }
}

/// Fon vazifasini ishga tushiradi (navbat: bir vaqtda bitta)
pub fn spawn_job(st: AppState, id: Uuid) {
    tokio::spawn(async move {
        let Ok(_permit) = st.audio_gate.clone().acquire_owned().await else { return };
        // Kalit har vazifa oldidan olinadi: navbatda kutganda almashtirilgan bo'lishi mumkin
        match llm_keys::chat_llm(&st).await {
            Some(_) => run_job(&st, id, &LlmAnalyst(&st)).await,
            None => {
                let _ = sqlx::query("UPDATE lesson_audio SET status = 'processing' WHERE id = $1 AND status = 'queued'")
                    .bind(id)
                    .execute(&st.db)
                    .await;
                fail(&st, id, "llm_key").await
            }
        }
    });
}

/// API qayta ishga tushganda: to'xtab qolgan vazifalarni navbatga qaytaradi
pub async fn resume(st: &AppState) {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "UPDATE lesson_audio SET status = 'queued' WHERE status IN ('queued', 'processing') AND input IS NOT NULL RETURNING id",
    )
    .fetch_all(&st.db)
    .await
    .unwrap_or_default();
    let _ = sqlx::query("UPDATE lesson_audio SET status = 'failed', error = 'internal' WHERE status IN ('queued', 'processing') AND input IS NULL")
        .execute(&st.db)
        .await;
    if !ids.is_empty() {
        tracing::info!(count = ids.len(), "to'xtab qolgan audio vazifalari davom ettirilmoqda");
    }
    for id in ids {
        spawn_job(st.clone(), id);
    }
}

/// Eski xatolar va hech bir qatorga tegishli bo'lmagan fayllarni tozalaydi (jobs.rs har 10 daqiqada chaqiradi)
pub async fn cleanup(st: &AppState) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM lesson_audio WHERE status = 'failed' AND updated_at < now() - interval '7 days'")
        .execute(&st.db)
        .await?;
    let used: std::collections::HashSet<String> = sqlx::query_scalar::<_, String>("SELECT DISTINCT text_hash FROM lesson_audio")
        .fetch_all(&st.db)
        .await?
        .into_iter()
        .map(|h| audio_key(&h))
        .collect();
    let old = chrono::Utc::now() - chrono::Duration::hours(1);
    for (key, modified) in st.storage.list(Space::Private, AUDIO_PREFIX).await? {
        if modified < old && is_audio_key(&key) && !used.contains(&key) {
            st.storage.delete(Space::Private, &key).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- saqlash

const AUDIO_PREFIX: &str = "audio";

fn audio_key(hash: &str) -> String {
    format!("{AUDIO_PREFIX}/{hash}.mp3")
}

fn is_audio_name(name: &str) -> bool {
    name.strip_suffix(".mp3").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn is_audio_key(key: &str) -> bool {
    key.strip_prefix("audio/").is_some_and(is_audio_name)
}

fn storage_error(e: anyhow::Error) -> AppError {
    tracing::error!("fayl saqlash xatosi: {e:#}");
    AppError::Conflict("Fayl omboriga ulanib bo'lmadi, birozdan keyin urinib ko'ring".into())
}

/// Ovoz servisi `AUDIO_DIR` ga yozgan mp3 ni omborga ko'chiradi. Fayl bo'lmasa `false`.
/// Lokal nusxa faqat yozish muvaffaqiyatli tugagandan keyin o'chiriladi.
async fn store_rendered(st: &AppState, hash: &str) -> Result<bool, &'static str> {
    let path = st.cfg.audio.dir.join(format!("{hash}.mp3"));
    let Ok(bytes) = tokio::fs::read(&path).await else { return Ok(false) };
    st.storage.put(Space::Private, &audio_key(hash), bytes, "audio/mpeg").await.map_err(|e| {
        tracing::error!("audio saqlanmadi: {e:#}");
        "internal"
    })?;
    let _ = tokio::fs::remove_file(&path).await;
    Ok(true)
}

/// API ishga tushganda `AUDIO_DIR` da qolgan (eski) mp3 fayllarni omborga ko'chiradi.
/// Bulutga o'tilganda lokal ombordagi audiolar ham nusxalanadi.
pub async fn import_local(st: &AppState) {
    let mut moved = 0;
    let mut sources = vec![(st.cfg.audio.dir.clone(), true)];
    if st.storage.remote {
        sources.push((st.cfg.storage.dir.join("private").join(AUDIO_PREFIX), false));
    }
    for (dir, remove) in sources {
        let Ok(mut entries) = tokio::fs::read_dir(&dir).await else { continue };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let name = entry.file_name().to_string_lossy().to_string();
            if !is_audio_name(&name) {
                continue;
            }
            let key = format!("{AUDIO_PREFIX}/{name}");
            let result = async {
                if !st.storage.exists(Space::Private, &key).await? {
                    let bytes = tokio::fs::read(entry.path()).await?;
                    st.storage.put(Space::Private, &key, bytes, "audio/mpeg").await?;
                    moved += 1;
                }
                if remove {
                    tokio::fs::remove_file(entry.path()).await?;
                }
                anyhow::Ok(())
            }
            .await;
            if let Err(e) = result {
                tracing::warn!("audio ko'chirilmadi ({name}): {e:#}");
            }
        }
    }
    if moved > 0 {
        tracing::info!(count = moved, "audio fayllar omborga ko'chirildi");
    }
}

// ---------------------------------------------------------------- tinglash

async fn audio_group(st: &AppState, user: &AuthUser, id: Uuid) -> AppResult<(Uuid, String, String)> {
    let (group_id, hash, status): (Uuid, String, String) =
        sqlx::query_as("SELECT group_id, text_hash, status FROM lesson_audio WHERE id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?
            .ok_or(AppError::NotFound("Audio"))?;
    ensure_listen(st, user, group_id).await?;
    if status != "ready" {
        return Err(AppError::Conflict("Audio hali tayyor emas".into()));
    }
    Ok((group_id, hash, status))
}

/// Pleer uchun: davomiylik va so'z vaqtlari (gaplar → so'zlar)
pub async fn detail(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let (group_id, ..) = audio_group(&st, &user, id).await?;
    let (dur, timeline): (i32, Value) = sqlx::query_as("SELECT duration_ms, timeline FROM lesson_audio WHERE id = $1")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({
        "id": id,
        "group_id": group_id,
        "duration_ms": dur,
        "sentences": timeline["sentences"],
        "notes": timeline["notes"],
    })))
}

/// Mp3 fayl. Panel uni Authorization sarlavhasi bilan yuklab, blob sifatida ijro etadi (havolada token yo'q).
pub async fn file(user: AuthUser, State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Response> {
    let (_, hash, _) = audio_group(&st, &user, id).await?;
    let bytes = st
        .storage
        .get(Space::Private, &audio_key(&hash))
        .await
        .map_err(storage_error)?
        .ok_or(AppError::NotFound("Audio fayl"))?;
    let mut res = (StatusCode::OK, bytes).into_response();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("audio/mpeg"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(res)
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{Arc, Mutex},
    };

    use axum::{Router, routing::{get, post}};
    use chrono::NaiveDate;

    use super::*;
    use crate::{
        config::Config,
        modules::lesson_plan::{PlanInput, PlanItemInput},
        modules::voices::VoicesInput,
        test_support::{self as ts, person_in},
    };

    struct FakeAnalyst(Result<String, &'static str>);
    impl Analyst for FakeAnalyst {
        async fn analyse(&self, _chunk: &str) -> Result<String, &'static str> {
            self.0.clone()
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn chosen_voices_reach_the_tts_service_and_make_old_audio_stale(db: sqlx::PgPool) {
        let (st, dir) = state(db.clone(), "");
        let (url, seen) = fake_tts(dir.clone(), 200).await;
        let mut cfg = (*st.cfg).clone();
        cfg.audio.tts_url = url;
        let st = AppState::for_test_with(db.clone(), cfg);
        let w = world(&db).await;
        let it = add_item(&db, w.group, 1, "1-dars", "JavaScript dasturlash tilida 2 ta modul bor.").await;

        // tanlanmagan — standart ovozlar, hash eskicha
        let Queued::Started(id) = queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap() else { panic!() };
        run_job(&st, id, &FakeAnalyst(Ok(GOOD.into()))).await;
        assert_eq!(seen.lock().unwrap()[0]["voices"], json!({ "uz": "uz-UZ-MadinaNeural", "en": "en-US-AriaNeural", "ru": "ru-RU-SvetlanaNeural", "tr": "tr-TR-EmelNeural", "ko": "ko-KR-SunHiNeural" }));
        let (_, hash): (String, String) = sqlx::query_as("SELECT status, text_hash FROM lesson_audio WHERE id = $1").bind(id).fetch_one(&db).await.unwrap();
        assert_eq!(hash, audio::content_hash("1-dars", "JavaScript dasturlash tilida 2 ta modul bor."));

        // faqat owner/admin tanlaydi; noto'g'ri yoki tilga mos kelmaydigan ovoz rad etiladi
        let pick = |en: &str| VoicesInput { uz: None, en: Some(en.into()), ru: None, tr: None, ko: None };
        for u in [&w.teacher, &w.manager, &w.student] {
            assert!(matches!(voices::put(u.clone(), State(st.clone()), Json(pick("en-US-EmmaNeural"))).await, Err(AppError::Forbidden)));
            assert!(matches!(voices::get(u.clone(), State(st.clone())).await, Err(AppError::Forbidden)));
        }
        assert!(matches!(voices::put(w.admin.clone(), State(st.clone()), Json(pick("uz-UZ-SardorNeural"))).await, Err(AppError::BadRequest(_))));
        assert!(matches!(voices::put(w.admin.clone(), State(st.clone()), Json(pick("en-US-X'; DROP--Neural"))).await, Err(AppError::BadRequest(_))));
        let saved = voices::put(w.admin.clone(), State(st.clone()), Json(pick("en-US-EmmaNeural"))).await.unwrap().0;
        assert_eq!((saved.selected.en.as_str(), saved.selected.uz.as_str()), ("en-US-EmmaNeural", "uz-UZ-MadinaNeural"));

        // boshqa admin (boshqa biznes) ovozlari ta'sirlanmaydi
        let other = ts::person(&db, Role::Admin, "adm2").await;
        assert_eq!(voices::get(other, State(st.clone())).await.unwrap().0.selected, Voices::default());

        // eski audio eskirdi: holat "none", qayta yaratsa — yangi hash va yangi ovoz uzatiladi
        let ov = overview(w.teacher.clone(), State(st.clone()), Path(w.group)).await.unwrap().0;
        assert_eq!(ov.items[0].status, "none", "ovoz almashdi — eski audio mos emas");
        let Queued::Started(id2) = queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap() else { panic!() };
        run_job(&st, id2, &FakeAnalyst(Ok(GOOD.into()))).await;
        let sent = seen.lock().unwrap().last().unwrap().clone();
        assert_eq!(sent["voices"]["en"], "en-US-EmmaNeural");
        assert_ne!(sent["job"], hash.as_str());
        let ov = overview(w.teacher.clone(), State(st.clone()), Path(w.group)).await.unwrap().0;
        assert_eq!(ov.items[0].status, "ready");

        // standartga qaytsa — eski audio yana mos keladi (hash eskicha)
        let _ = voices::put(w.admin.clone(), State(st.clone()), Json(pick("en-US-AriaNeural"))).await.unwrap();
        let ov = overview(w.teacher.clone(), State(st.clone()), Path(w.group)).await.unwrap().0;
        assert_eq!(ov.items[0].status, "ready");
    }

    const GOOD: &str = r#"{"main":"uz","others":[{"t":"JavaScript","l":"en"},{"t":"Python","l":"en"}]}"#;

    /// Soxta ovoz servisi: so'rovlarni yig'adi, muvaffaqiyatli bo'lsa `<job>.mp3` yozadi
    async fn fake_tts(dir: PathBuf, status: u16) -> (String, Arc<Mutex<Vec<Value>>>) {
        let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
        let s2 = seen.clone();
        let app = Router::new().route("/health", get(|| async { "ok" })).route(
            "/synthesize",
            post(move |Json(body): Json<Value>| {
                let (s3, dir) = (s2.clone(), dir.clone());
                async move {
                    s3.lock().unwrap().push(body.clone());
                    if status != 200 {
                        return (StatusCode::from_u16(status).unwrap(), Json(json!({ "detail": "x" })));
                    }
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join(format!("{}.mp3", body["job"].as_str().unwrap())), b"ID3fake-mp3").unwrap();
                    let words = json!([{ "w": "Salom", "lang": "uz", "s": 0, "e": 500 }]);
                    (StatusCode::OK, Json(json!({
                        "duration_ms": 4200,
                        "sentences": [{ "p": 0, "s": 0, "e": 4200, "words": words }],
                        "notes": [],
                    })))
                }
            }),
        );
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (format!("http://{addr}"), seen)
    }

    fn state(db: sqlx::PgPool, tts_url: &str) -> (AppState, PathBuf) {
        let mut cfg = Config::for_test();
        cfg.audio.tts_url = tts_url.to_string();
        cfg.audio.dir = std::env::temp_dir().join(format!("tc-audio-{}", Uuid::new_v4()));
        let dir = cfg.audio.dir.clone();
        (AppState::for_test_with(db, cfg), dir)
    }

    struct World {
        admin: AuthUser,
        teacher: AuthUser,
        manager: AuthUser,
        student: AuthUser,
        group: Uuid,
    }

    async fn world(db: &sqlx::PgPool) -> World {
        let admin = ts::person(db, Role::Admin, "adm1").await;
        let teacher = person_in(db, Role::Teacher, "teach1", Some(admin.id)).await;
        let manager = person_in(db, Role::Manager, "men1", Some(admin.id)).await;
        let student = person_in(db, Role::Student, "stud1", Some(admin.id)).await;
        let course = ts::course_in(db, admin.id).await;
        let group = ts::group(db, course, teacher.id, manager.id, "draft", NaiveDate::from_ymd_opt(2027, 1, 11).unwrap(), 10).await;
        sqlx::query("INSERT INTO enrollments (group_id, student_id, joined_at) VALUES ($1, $2, CURRENT_DATE)")
            .bind(group)
            .bind(student.id)
            .execute(db)
            .await
            .unwrap();
        World { admin, teacher, manager, student, group }
    }

    async fn add_item(db: &sqlx::PgPool, group: Uuid, pos: i32, title: &str, content: &str) -> PlanRow {
        sqlx::query("INSERT INTO lesson_plan_items (group_id, position, title, content) VALUES ($1, $2, $3, $4)")
            .bind(group)
            .bind(pos)
            .bind(title)
            .bind(content)
            .execute(db)
            .await
            .unwrap();
        (pos, title.into(), content.into())
    }

    async fn status_of(db: &sqlx::PgPool, id: Uuid) -> (String, Option<String>) {
        sqlx::query_as("SELECT status, error FROM lesson_audio WHERE id = $1").bind(id).fetch_one(db).await.unwrap()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn overview_shows_states_and_enforces_access(db: sqlx::PgPool) {
        let (st, _) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        add_item(&db, w.group, 1, "1-dars", "Qisqa matn.").await;
        add_item(&db, w.group, 2, "2-dars", &"x".repeat(2100)).await;
        add_item(&db, w.group, 3, "3-dars", "   ").await;
        let s = || State(st.clone());

        let o = overview(w.teacher.clone(), s(), Path(w.group)).await.unwrap().0;
        assert_eq!((o.max_chars, o.daily_limit, o.used_today), (2000, 5, 0));
        assert!(!o.ai_ready && !o.tts_ready, "kalit ham, servis ham yo'q");
        let got: Vec<_> = o.items.iter().map(|i| (i.position, i.status.as_str(), i.too_long, i.empty)).collect();
        assert_eq!(got, vec![(1, "none", false, false), (2, "none", true, false), (3, "none", false, true)]);

        // o'z guruhidagi o'quvchi ko'radi; boshqa o'quvchi — 403; boshqa markaz — 404
        assert!(overview(w.student.clone(), s(), Path(w.group)).await.is_ok());
        let stranger = person_in(&db, Role::Student, "stud2", Some(w.admin.id)).await;
        assert!(matches!(overview(stranger, s(), Path(w.group)).await, Err(AppError::Forbidden)));
        let other = ts::person(&db, Role::Admin, "adm2").await;
        assert!(matches!(overview(other, s(), Path(w.group)).await, Err(AppError::NotFound(_))));
        // o'quvchi yarata olmaydi
        let req = || Json(GenerateReq::default());
        assert!(matches!(generate(w.student.clone(), s(), Path((w.group, 1)), req()).await, Err(AppError::Forbidden)));
        assert!(matches!(generate_all(w.student, s(), Path(w.group)).await, Err(AppError::Forbidden)));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn student_can_request_only_own_group_audio(db: sqlx::PgPool) {
        let (st, _) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        let item = add_item(&db, w.group, 1, "1-dars", "Matn.").await;
        let ask = |u: &AuthUser| request_by_student(u.clone(), State(st.clone()), Path((w.group, 1)));

        assert!(matches!(ask(&w.teacher).await, Err(AppError::Forbidden)));
        let stranger = person_in(&db, Role::Student, "stud2", Some(w.admin.id)).await;
        assert!(matches!(ask(&stranger).await, Err(AppError::Forbidden)));
        assert!(matches!(ask(&w.student).await, Err(AppError::Conflict(m)) if m.contains("o'qituvchingizga")), "AI kalit yo'q");

        // O'qituvchi navbatga qo'ygan audioni o'quvchi ikkinchi marta yaratmaydi
        let Queued::Started(id) = queue_item(&st, &w.teacher, w.group, &item, false, true).await.unwrap() else { panic!() };
        assert_eq!(ask(&w.student).await.unwrap().0.status, "queued");
        // Yaqinda xato bilan tugagan — darrov qayta navbatga tushmaydi
        fail(&st, id, "tts_down").await;
        assert_eq!(ask(&w.student).await.unwrap().0.status, "failed");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn queue_validates_dedupes_and_limits(db: sqlx::PgPool) {
        let (st, _) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        let i1 = add_item(&db, w.group, 1, "1-dars", "JavaScript haqida.").await;
        let empty = add_item(&db, w.group, 2, "2-dars", " ").await;
        let long = add_item(&db, w.group, 3, "3-dars", &"x".repeat(2001)).await;

        assert!(matches!(queue_item(&st, &w.teacher, w.group, &empty, false, true).await, Err(AppError::BadRequest(_))));
        assert!(matches!(queue_item(&st, &w.teacher, w.group, &long, false, true).await, Err(AppError::BadRequest(m)) if m.contains("2000")));
        assert!(matches!(queue_item(&st, &w.teacher, w.group, &i1, false, false).await, Err(AppError::Conflict(_))), "AI kalit yo'q");

        let Queued::Started(id) = queue_item(&st, &w.teacher, w.group, &i1, false, true).await.unwrap() else { panic!("boshlanmadi") };
        assert_eq!(status_of(&db, id).await.0, "queued");
        let input: Option<String> = sqlx::query_scalar("SELECT input FROM lesson_audio WHERE id = $1").bind(id).fetch_one(&db).await.unwrap();
        assert_eq!(input.as_deref(), Some("1-dars\n\nJavaScript haqida."), "matn nusxasi saqlanadi");
        assert_eq!(queue_item(&st, &w.teacher, w.group, &i1, false, true).await.unwrap(), Queued::Existing, "ikkinchi marta navbatga tushmaydi");
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM lesson_audio").fetch_one(&db).await.unwrap();
        assert_eq!(n, 1);

        // kunlik limit (5): yana 4 ta boshqa matn, 6-si rad etiladi
        for k in 0..4 {
            let it = add_item(&db, w.group, 10 + k, "d", &format!("matn {k}")).await;
            assert!(matches!(queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap(), Queued::Started(_)));
        }
        let it = add_item(&db, w.group, 20, "d", "oxirgi").await;
        assert!(matches!(queue_item(&st, &w.teacher, w.group, &it, false, true).await, Err(AppError::TooManyRequests(_))));
        assert_eq!(overview(w.admin, State(st.clone()), Path(w.group)).await.unwrap().0.used_today, 5);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn job_creates_audio_and_everyone_can_listen(db: sqlx::PgPool) {
        let (mut st, dir) = state(db.clone(), "");
        let (url, seen) = fake_tts(dir.clone(), 200).await;
        let mut cfg = (*st.cfg).clone();
        cfg.audio.tts_url = url;
        st = AppState::for_test_with(db.clone(), cfg);
        let w = world(&db).await;
        let it = add_item(&db, w.group, 1, "1-dars", "JavaScript dasturlash tilida 2 ta modul bor.").await;
        let Queued::Started(id) = queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap() else { panic!() };

        run_job(&st, id, &FakeAnalyst(Ok(GOOD.into()))).await;
        assert_eq!(status_of(&db, id).await, ("ready".into(), None));
        let (dur, input, hash): (i32, Option<String>, String) =
            sqlx::query_as("SELECT duration_ms, input, text_hash FROM lesson_audio WHERE id = $1").bind(id).fetch_one(&db).await.unwrap();
        assert_eq!((dur, input), (4200, None), "nusxa tozalanadi");

        // ovoz servisiga: hash, matn, asosiy til va faqat matnda haqiqatan bor iboralar ("Python" uydirma — tashlangan)
        let body = seen.lock().unwrap()[0].clone();
        assert_eq!(body["job"], hash.as_str());
        assert_eq!(body["main"], "uz");
        assert_eq!(body["others"], json!([{ "text": "JavaScript", "lang": "en" }]));
        assert!(body["text"].as_str().unwrap().starts_with("1-dars\n\nJavaScript"));

        // tinglash: o'qituvchi, menejer, o'z o'quvchisi; boshqa markaz 404
        for u in [&w.teacher, &w.manager, &w.student] {
            let d = detail(u.clone(), State(st.clone()), Path(id)).await.unwrap().0;
            assert_eq!(d["duration_ms"], 4200);
            assert_eq!(d["sentences"][0]["words"][0]["w"], "Salom");
            let f = file(u.clone(), State(st.clone()), Path(id)).await.unwrap();
            assert_eq!(f.headers()[header::CONTENT_TYPE], "audio/mpeg");
            assert_eq!(axum::body::to_bytes(f.into_body(), 1 << 20).await.unwrap().as_ref(), b"ID3fake-mp3");
        }
        let other = ts::person(&db, Role::Admin, "adm2").await;
        assert!(matches!(detail(other.clone(), State(st.clone()), Path(id)).await, Err(AppError::NotFound(_))));
        assert!(matches!(file(other, State(st.clone()), Path(id)).await, Err(AppError::NotFound(_))));
        assert!(matches!(detail(w.teacher.clone(), State(st.clone()), Path(Uuid::new_v4())).await, Err(AppError::NotFound(_))));

        // endi navbatga qo'yish — tayyor (so'rov yo'q)
        assert_eq!(queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap(), Queued::Existing);

        // boshqa guruhda xuddi shu matn: AI ham, ovoz servisi ham kerak emas (kalit yo'q bo'lsa ham)
        let course = ts::course_in(&db, w.admin.id).await;
        let g2 = ts::group(&db, course, w.teacher.id, w.manager.id, "draft", NaiveDate::from_ymd_opt(2027, 2, 1).unwrap(), 10).await;
        let it2 = add_item(&db, g2, 1, "1-dars", "JavaScript dasturlash tilida 2 ta modul bor.").await;
        let calls = seen.lock().unwrap().len();
        assert_eq!(queue_item(&st, &w.teacher, g2, &it2, false, false).await.unwrap(), Queued::Reused);
        assert_eq!(seen.lock().unwrap().len(), calls);
        let (status, reused): (String, bool) = sqlx::query_as("SELECT status, reused FROM lesson_audio WHERE group_id = $1").bind(g2).fetch_one(&db).await.unwrap();
        assert_eq!((status.as_str(), reused), ("ready", true));

        // force — qayta yaratadi (qator vaqtincha navbatga qaytadi)
        assert!(matches!(queue_item(&st, &w.teacher, w.group, &it, true, true).await.unwrap(), Queued::Started(_)));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn job_failures_get_clear_codes_and_can_be_retried(db: sqlx::PgPool) {
        let w = world(&db).await;
        let it = add_item(&db, w.group, 1, "1-dars", "Matn bor.").await;
        let (ok_state, dir) = state(db.clone(), "");
        let (bad_url, _) = fake_tts(dir.clone(), 502).await;
        let mk = |url: String| {
            let mut cfg = (*ok_state.cfg).clone();
            cfg.audio.tts_url = url;
            AppState::for_test_with(db.clone(), cfg)
        };
        let cases: Vec<(AppState, FakeAnalyst, &str)> = vec![
            (mk("http://127.0.0.1:1".into()), FakeAnalyst(Err("llm_limit")), "llm_limit"),
            (mk("http://127.0.0.1:1".into()), FakeAnalyst(Ok("javob emas".into())), "llm_other"),
            (mk("http://127.0.0.1:1".into()), FakeAnalyst(Ok(GOOD.into())), "tts_down"),
            (mk(bad_url), FakeAnalyst(Ok(GOOD.into())), "tts_failed"),
        ];
        for (st, analyst, code) in cases {
            let Queued::Started(id) = queue_item(&st, &w.teacher, w.group, &it, true, true).await.unwrap() else { panic!() };
            run_job(&st, id, &analyst).await;
            assert_eq!(status_of(&db, id).await, ("failed".into(), Some(code.into())), "{code}");
            let input: Option<String> = sqlx::query_scalar("SELECT input FROM lesson_audio WHERE id = $1").bind(id).fetch_one(&db).await.unwrap();
            assert!(input.is_none());
            // xato bilan tugagan tayyor emas: detail 409
            assert!(matches!(detail(w.teacher.clone(), State(st.clone()), Path(id)).await, Err(AppError::Conflict(_))));
            let o = overview(w.teacher.clone(), State(st), Path(w.group)).await.unwrap().0;
            assert_eq!((o.items[0].status.as_str(), o.items[0].error.as_deref()), ("failed", Some(code)));
        }
        // xato qayta yaratishni to'smaydi: force'siz ham qayta navbatga tushadi
        let Queued::Started(id) = queue_item(&ok_state, &w.teacher, w.group, &it, false, true).await.unwrap() else { panic!() };
        assert_eq!(status_of(&db, id).await, ("queued".into(), None));
        // ikki marta ishga tushirsa ham bitta ish bajariladi (queued bo'lmasa — jim qaytadi)
        run_job(&ok_state, id, &FakeAnalyst(Err("llm_busy"))).await;
        run_job(&ok_state, id, &FakeAnalyst(Ok(GOOD.into()))).await;
        assert_eq!(status_of(&db, id).await, ("failed".into(), Some("llm_busy".into())));
    }

    #[tokio::test]
    async fn analyse_text_merges_chunks_and_reports_errors() {
        let long = (0..30).map(|i| format!("{i}-abzats JavaScript haqida uzun gap bo'lib ketdi {}", "so'z ".repeat(60))).collect::<Vec<_>>().join("\n\n");
        assert!(audio::chunks(&long, audio::CHUNK_CHARS).len() > 1);
        let a = analyse_text(&FakeAnalyst(Ok(GOOD.into())), &long).await.unwrap();
        assert_eq!(a.main, "uz");
        assert_eq!(a.others.len(), 1, "takrorlar bitta bo'ladi: {:?}", a.others);
        assert_eq!(analyse_text(&FakeAnalyst(Err("llm_key")), &long).await.unwrap_err(), "llm_key");
        assert_eq!(analyse_text(&FakeAnalyst(Ok("xato".into())), &long).await.unwrap_err(), "llm_other");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn saving_the_plan_drops_only_outdated_audio(db: sqlx::PgPool) {
        let (st, _) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        for (pos, t, c) in [(1, "A", "matn bir"), (2, "B", "matn ikki")] {
            let it = add_item(&db, w.group, pos, t, c).await;
            assert!(matches!(queue_item(&st, &w.teacher, w.group, &it, false, true).await.unwrap(), Queued::Started(_)));
        }
        let item = |t: &str, c: &str| PlanItemInput { title: t.into(), content: c.into(), source: None, file_name: None };
        // 1-dars o'zgarmadi (hatto o'rni almashdi), 2-darsning matni o'zgardi
        let items = vec![item("B2", "yangi matn"), item("A", "matn bir")];
        let _ = lesson_plan::put(w.teacher.clone(), State(st.clone()), Path(w.group), Json(PlanInput { items })).await.unwrap();
        let left: Vec<String> = sqlx::query_scalar("SELECT text_hash FROM lesson_audio WHERE group_id = $1").bind(w.group).fetch_all(&db).await.unwrap();
        assert_eq!(left, vec![audio::content_hash("A", "matn bir")]);
        let o = overview(w.teacher, State(st), Path(w.group)).await.unwrap().0;
        assert_eq!(o.items.iter().map(|i| i.status.as_str()).collect::<Vec<_>>(), vec!["none", "queued"], "o'rni almashgan darsning audiosi saqlandi");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn resume_fails_orphans_and_cleanup_removes_only_unused_old_files(db: sqlx::PgPool) {
        let (st, work) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        let h = |c: char| c.to_string().repeat(64);
        sqlx::query("INSERT INTO lesson_audio (group_id, text_hash, chars, status) VALUES ($1, $2, 5, 'processing')")
            .bind(w.group)
            .bind(h('a'))
            .execute(&db)
            .await
            .unwrap();
        resume(&st).await;
        let (s, e): (String, Option<String>) = sqlx::query_as("SELECT status, error FROM lesson_audio").fetch_one(&db).await.unwrap();
        assert_eq!((s.as_str(), e.as_deref()), ("failed", Some("internal")), "nusxasi yo'q — davom ettirib bo'lmaydi");

        // ombordagi fayllar: bog'langan (eski), bog'lanmagan eski, bog'lanmagan yangi, begona nom
        let dir = st.cfg.storage.dir.join("private/audio");
        std::fs::create_dir_all(&dir).unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for (name, age) in [(format!("{}.mp3", h('a')), Some(old)), (format!("{}.mp3", h('b')), Some(old)), (format!("{}.mp3", h('c')), None), ("eslatma.txt".into(), Some(old))] {
            let f = std::fs::File::create(dir.join(&name)).unwrap();
            if let Some(t) = age {
                f.set_modified(t).unwrap();
            }
        }
        cleanup(&st).await.unwrap();
        let mut left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        left.sort();
        assert_eq!(left, vec![format!("{}.mp3", h('a')), format!("{}.mp3", h('c')), "eslatma.txt".to_string()]);

        // eski `AUDIO_DIR` dagi fayl ishga tushishda omborga ko'chadi; boshqa fayllarga tegilmaydi
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join(format!("{}.mp3", h('d'))), b"ID3").unwrap();
        std::fs::write(work.join("boshqa.txt"), b"x").unwrap();
        import_local(&st).await;
        assert!(!work.join(format!("{}.mp3", h('d'))).exists() && work.join("boshqa.txt").exists());
        assert_eq!(st.storage.get(Space::Private, &audio_key(&h('d'))).await.unwrap().unwrap(), b"ID3");
    }

    /// Haqiqiy HTTP orqali: marshrutlar, auth va huquqlar
    #[sqlx::test(migrations = "../../migrations")]
    async fn audio_over_http(db: sqlx::PgPool) {
        let (st, _) = state(db.clone(), "http://127.0.0.1:1");
        let w = world(&db).await;
        add_item(&db, w.group, 1, "1-dars", "Salom dunyo.").await;
        let (tt, ts_) = (ts::token(&st, &w.teacher).await, ts::token(&st, &w.student).await);
        let app = crate::modules::router().with_state(st.clone());
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let base = format!("http://{addr}/api");
        let c = reqwest::Client::new();

        let r = c.get(format!("{base}/groups/{}/plan/audio", w.group)).send().await.unwrap();
        assert_eq!(r.status(), 401);
        let r = c.get(format!("{base}/groups/{}/plan/audio", w.group)).bearer_auth(&ts_).send().await.unwrap();
        assert_eq!(r.status(), 200, "o'z o'quvchisi ko'ra oladi");
        let r = c.post(format!("{base}/groups/{}/plan/1/audio", w.group)).bearer_auth(&ts_).json(&json!({})).send().await.unwrap();
        assert_eq!(r.status(), 403, "o'quvchi yarata olmaydi");
        let r = c.post(format!("{base}/groups/{}/plan/1/audio", w.group)).bearer_auth(&tt).json(&json!({})).send().await.unwrap();
        assert_eq!(r.status(), 409, "AI kalit tanlanmagan");
        let v: Value = r.json().await.unwrap();
        assert!(v["message"].as_str().unwrap().contains("Chatbot uchun"), "{v}");
        let r = c.post(format!("{base}/groups/{}/plan/9/audio", w.group)).bearer_auth(&tt).json(&json!({})).send().await.unwrap();
        assert_eq!(r.status(), 404, "bunday dars yo'q");
        let r = c.get(format!("{base}/lesson-audio/{}/file", Uuid::new_v4())).bearer_auth(&tt).send().await.unwrap();
        assert_eq!(r.status(), 404);
    }
}
