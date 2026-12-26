//! Landing tashrifchilari: ikkita HttpOnly cookie.
//! `tc_vid` — qurilma (1 yil, har kirishda uzayadi); `tc_sid` — sessiya (15 daqiqa faolsizlikdan keyin tugaydi,
//! keyingi so'rovda yangisi ochiladi, tarix shu qurilmaga bog'lanib qoladi). IP va User-Agent saqlanmaydi.

use std::net::SocketAddr;

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, header},
    response::{AppendHeaders, IntoResponse},
};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    i18n::Lang,
    limits::Policy,
    modules::chat::client_ip,
    state::AppState,
};

pub const VISITOR_COOKIE: &str = "tc_vid";
pub const SESSION_COOKIE: &str = "tc_sid";
pub const SESSION_MINUTES: i32 = 15;
const VISITOR_MAX_AGE: i64 = 365 * 24 * 3600;

pub fn cookie(headers: &HeaderMap, name: &str) -> Option<Uuid> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .and_then(|(_, v)| Uuid::parse_str(v).ok())
}

fn set_cookie(name: &str, value: Uuid, max_age: i64, secure: bool) -> String {
    // Path=/api/public: panel so'rovlariga (bir xil host) qo'shilib ketmasin
    let secure = if secure { "; Secure" } else { "" };
    format!("{name}={value}; Path=/api/public; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}")
}

fn device(ua: &str) -> &'static str {
    let ua = ua.to_ascii_lowercase();
    if ua.contains("ipad") || ua.contains("tablet") || (ua.contains("android") && !ua.contains("mobile")) {
        "tablet"
    } else if ua.contains("mobi") || ua.contains("iphone") {
        "mobile"
    } else {
        "desktop"
    }
}

/// Faqat domen nomi (to'liq manzilda shaxsiy ma'lumot bo'lishi mumkin)
fn referrer_host(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw).ok()?;
    url.host_str().map(|h| h.chars().take(100).collect())
}

fn clean_path(raw: &str) -> String {
    let p = raw.split(['?', '#']).next().unwrap_or("/");
    if p.starts_with('/') { p.chars().take(200).collect() } else { "/".into() }
}

#[derive(Debug, Deserialize)]
pub struct VisitReq {
    pub path: String,
    pub lang: Option<String>,
    pub referrer: Option<String>,
    /// `true` — sahifa ochildi; `false` — faqat sessiyani uzaytirish
    #[serde(default)]
    pub view: bool,
}

pub async fn visit(
    State(st): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(r): Json<VisitReq>,
) -> AppResult<impl IntoResponse> {
    let lang = r.lang.as_deref().and_then(Lang::parse).unwrap_or_default();
    let ip = format!("ip:{}", client_ip(st.cfg.trust_proxy, &headers, peer));
    let secure = headers.get("x-forwarded-proto").and_then(|v| v.to_str().ok()).is_some_and(|v| v.starts_with("https"));

    // Cookie'dagi id bazada bo'lsagina qabul qilinadi (mijoz o'zi o'ylab topgan id emas)
    let known: Option<Uuid> = match cookie(&headers, VISITOR_COOKIE) {
        Some(id) => sqlx::query_scalar("UPDATE visitors SET last_seen = now() WHERE id = $1 RETURNING id")
            .bind(id)
            .fetch_optional(&st.db)
            .await?,
        None => None,
    };
    let live: Option<Uuid> = match (known, cookie(&headers, SESSION_COOKIE)) {
        (Some(vid), Some(sid)) => {
            sqlx::query_scalar(
                "UPDATE visitor_sessions SET last_at = now(), page_views = page_views + $3
                 WHERE id = $1 AND visitor_id = $2 AND last_at > now() - make_interval(mins => $4) RETURNING id",
            )
            .bind(sid)
            .bind(vid)
            .bind(i32::from(r.view))
            .bind(SESSION_MINUTES)
            .fetch_optional(&st.db)
            .await?
        }
        _ => None,
    };

    let (visitor, session, new_session) = match (known, live) {
        (Some(v), Some(s)) => (v, s, false),
        _ => {
            // Yangi yozuv yaratish cheklanadi (bazani to'ldirishga qarshi)
            if !st.limits.check(Policy::Visit, &[&ip]).await {
                return Err(AppError::TooManyRequests("Juda ko'p so'rov. Birozdan so'ng qayta urinib ko'ring"));
            }
            let mut tx = st.db.begin().await?;
            let vid: Uuid = match known {
                Some(v) => v,
                None => sqlx::query_scalar("INSERT INTO visitors DEFAULT VALUES RETURNING id").fetch_one(&mut *tx).await?,
            };
            sqlx::query("UPDATE visitors SET visits = visits + 1 WHERE id = $1").bind(vid).execute(&mut *tx).await?;
            let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("");
            let sid: Uuid = sqlx::query_scalar(
                "INSERT INTO visitor_sessions (visitor_id, page_views, lang, landing_path, device, referrer_host)
                 VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
            )
            .bind(vid)
            .bind(i32::from(r.view))
            .bind(lang.code())
            .bind(clean_path(&r.path))
            .bind(device(ua))
            .bind(r.referrer.as_deref().and_then(referrer_host))
            .fetch_one(&mut *tx)
            .await?;
            tx.commit().await?;
            (vid, sid, true)
        }
    };

    Ok((
        AppendHeaders([
            (header::SET_COOKIE, set_cookie(VISITOR_COOKIE, visitor, VISITOR_MAX_AGE, secure)),
            (header::SET_COOKIE, set_cookie(SESSION_COOKIE, session, i64::from(SESSION_MINUTES) * 60, secure)),
        ]),
        Json(json!({ "new_session": new_session, "returning": known.is_some() })),
    ))
}

/// Eski yozuvlar: sessiyalar 90 kun, qurilma 1 yil ko'rinmasa o'chiriladi
pub async fn cleanup(st: &AppState) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM visitor_sessions WHERE last_at < now() - interval '90 days'").execute(&st.db).await?;
    sqlx::query("DELETE FROM visitors WHERE last_seen < now() - interval '365 days'").execute(&st.db).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use sqlx::PgPool;

    async fn call(st: &AppState, cookies: &str) -> (bool, bool, Vec<String>) {
        let mut h = HeaderMap::new();
        if !cookies.is_empty() {
            h.insert(header::COOKIE, HeaderValue::from_str(cookies).unwrap());
        }
        let req = VisitReq { path: "/uz?x=1".into(), lang: Some("uz".into()), referrer: Some("https://google.com/search?q=a".into()), view: true };
        let res = visit(State(st.clone()), ConnectInfo("127.0.0.1:1".parse().unwrap()), h, Json(req))
            .await
            .unwrap()
            .into_response();
        let set: Vec<String> =
            res.headers().get_all(header::SET_COOKIE).iter().map(|v| v.to_str().unwrap().to_string()).collect();
        let body = axum::body::to_bytes(res.into_body(), 10_000).await.unwrap();
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
        (v["new_session"].as_bool().unwrap(), v["returning"].as_bool().unwrap(), set)
    }

    fn jar(set: &[String]) -> String {
        set.iter().map(|c| c.split(';').next().unwrap()).collect::<Vec<_>>().join("; ")
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn session_renews_after_idle_and_history_stays(db: PgPool) {
        let st = AppState::for_test(db.clone());
        let count = |sql: &'static str| sqlx::query_scalar::<_, i64>(sql).fetch_one(&db);

        let (new, returning, set) = call(&st, "").await;
        assert!(new && !returning);
        assert!(set[0].contains("HttpOnly") && set[0].contains("Max-Age=31536000") && set[1].contains("Max-Age=900"));
        assert!(!set[0].contains("Secure"), "http'da Secure qo'yilmaydi");
        let cookies = jar(&set);

        // Faol sessiya davom etadi
        let (new, returning, again) = call(&st, &cookies).await;
        assert!(!new && returning);
        assert_eq!(jar(&again), cookies);
        assert_eq!(count("SELECT count(*) FROM visitor_sessions").await.unwrap(), 1);
        assert_eq!(count("SELECT sum(page_views)::bigint FROM visitor_sessions").await.unwrap(), 2);

        // 16 daqiqa jim → shu qurilma, yangi sessiya; eskisi tarixda qoladi
        sqlx::query("UPDATE visitor_sessions SET last_at = now() - interval '16 minutes'").execute(&db).await.unwrap();
        let (new, returning, _) = call(&st, &cookies).await;
        assert!(new && returning);
        assert_eq!(count("SELECT count(*) FROM visitor_sessions").await.unwrap(), 2);
        assert_eq!(count("SELECT count(*) FROM visitors WHERE visits = 2").await.unwrap(), 1);

        // Soxta id qabul qilinmaydi
        let (_, returning, set) = call(&st, &format!("tc_vid={}", Uuid::new_v4())).await;
        assert!(!returning);
        assert!(!set[0].is_empty());
        assert_eq!(count("SELECT count(*) FROM visitors").await.unwrap(), 2);
        // Manzildan so'rov qismi, referrer'dan faqat domen
        let (path, host): (String, String) =
            sqlx::query_as("SELECT landing_path, referrer_host FROM visitor_sessions LIMIT 1").fetch_one(&db).await.unwrap();
        assert_eq!((path.as_str(), host.as_str()), ("/uz", "google.com"));
    }
}
