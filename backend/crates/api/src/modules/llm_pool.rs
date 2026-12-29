//! AI kalitlar navbati: kiritilgan hamma kalit bir barakaga ishlaydi.
//!
//! - har murojaat navbatdagi kalitdan boshlanadi (round-robin), shuning uchun yuk teng taqsimlanadi;
//! - kalit xato bersa (limit, uzilish, yaroqsiz kalit) so'rov darhol keyingisiga o'tadi;
//! - xato bergan kalit bir muddat "dam oladi" — navbat oxiriga tushadi, lekin boshqasi bo'lmasa baribir sinaladi.
//!
//! Doira: admin (tenant) kalitlari faqat o'sha markazga; ommaviy chat va fon vazifalari faqat owner'ning umumiy
//! kalitlarini ishlatadi.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use uuid::Uuid;

use crate::{
    domain::llm::{self, Failure},
    modules::llm_keys::{self, ChatLlm},
    state::AppState,
};

#[derive(Default)]
pub struct Pool {
    cursor: AtomicUsize,
    resting: Mutex<HashMap<Uuid, Instant>>,
}

fn rest_time(kind: Failure) -> Duration {
    Duration::from_secs(match kind {
        Failure::RateLimited => 60,
        Failure::InvalidKey | Failure::ModelNotFound => 3600,
        Failure::Unavailable | Failure::Network | Failure::Provider => 20,
    })
}

impl Pool {
    /// Navbat tartibi: tanlangan kalit (bo'lsa) birinchi, qolganlari aylanib; dam olayotganlari oxirida
    fn order(&self, mut keys: Vec<ChatLlm>, preferred: Option<Uuid>) -> Vec<ChatLlm> {
        if keys.len() > 1 {
            let n = self.cursor.fetch_add(1, Ordering::Relaxed) % keys.len();
            keys.rotate_left(n);
        }
        let resting = self.resting.lock().unwrap();
        let now = Instant::now();
        keys.sort_by_key(|k| {
            let rests = k.id.is_some_and(|id| resting.get(&id).is_some_and(|until| *until > now));
            (rests, preferred.is_some() && k.id != preferred)
        });
        keys
    }

    pub fn penalize(&self, key: &ChatLlm, kind: Failure) {
        if let Some(id) = key.id {
            self.resting.lock().unwrap().insert(id, Instant::now() + rest_time(kind));
        }
    }

    pub fn recovered(&self, key: &ChatLlm) {
        if let Some(id) = key.id {
            self.resting.lock().unwrap().remove(&id);
        }
    }
}

/// Shu doiradagi kalitlar navbat tartibida. Doirada kalit bo'lmasa — chatbot uchun tanlangan (yoki `.env`) kalit.
pub async fn candidates(st: &AppState, scope: Option<Uuid>, preferred: Option<Uuid>) -> Vec<ChatLlm> {
    let mut keys = llm_keys::scope_llms(st, scope).await;
    if keys.is_empty() {
        keys.extend(llm_keys::chat_llm(st).await);
    }
    st.pool.order(keys, preferred)
}

/// `start`-kalitdan boshlab hammasini sinaydi; hammasi vaqtinchalik xato bersa 3 soniyadan keyin yana bir aylanadi.
/// Muvaffaqiyatli kalitning indeksini ham qaytaradi.
pub async fn failover<T, F, Fut>(pool: &Pool, keys: &[ChatLlm], start: usize, call: F) -> Result<(usize, T), llm::Error>
where
    F: Fn(ChatLlm) -> Fut,
    Fut: Future<Output = Result<T, llm::Error>>,
{
    let mut last = llm::Error { kind: Failure::InvalidKey, status: None, detail: "AI kaliti yo'q".into() };
    for round in 0..2 {
        let mut transient = false;
        for step in 0..keys.len() {
            let i = (start + step) % keys.len();
            match call(keys[i].clone()).await {
                Ok(v) => {
                    pool.recovered(&keys[i]);
                    return Ok((i, v));
                }
                Err(e) => {
                    tracing::warn!(key = %keys[i].label, provider = keys[i].provider, status = ?e.status, "AI kaliti javob bermadi, keyingisi sinaladi");
                    transient |= matches!(e.kind, Failure::RateLimited | Failure::Unavailable | Failure::Network)
                        || e.status == Some(200);
                    pool.penalize(&keys[i], e.kind);
                    last = e;
                }
            }
        }
        if !transient || round == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    Err(last)
}

/// Oddiy (vositasiz) so'rov, owner kalitlari navbati bilan — fon vazifalari uchun
pub async fn complete(st: &AppState, system: &str, msgs: &[llm::Msg]) -> Result<String, llm::Error> {
    let keys = candidates(st, None, None).await;
    complete_with_keys(st, &keys, system, msgs).await
}

/// Berilgan kalitlar (masalan, bitta markazniki) navbati bilan
pub async fn complete_with_keys(st: &AppState, keys: &[ChatLlm], system: &str, msgs: &[llm::Msg]) -> Result<String, llm::Error> {
    complete_sized(st, keys, system, msgs, 1024).await
}

/// Xuddi shunday, javob uzunligi tanlanadi (dars matnini yozish kabi uzun javoblar uchun)
pub async fn complete_sized(
    st: &AppState,
    keys: &[ChatLlm],
    system: &str,
    msgs: &[llm::Msg],
    max_tokens: u32,
) -> Result<String, llm::Error> {
    failover(&st.pool, keys, 0, |k| async move {
        let url = llm::endpoint_url(k.provider, k.endpoint.as_deref(), &k.model);
        let http = llm::guarded_client(&url).await?;
        llm::complete_sized(&http, &url, k.provider, &k.key, &k.model, Some(system), msgs, max_tokens).await
    })
    .await
    .map(|(_, t)| t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(label: &str) -> ChatLlm {
        ChatLlm { id: Some(Uuid::new_v4()), provider: "groq", key: "k".into(), endpoint: None, model: "m".into(), label: label.into() }
    }

    fn labels(v: &[ChatLlm]) -> Vec<&str> {
        v.iter().map(|k| k.label.as_str()).collect()
    }

    #[test]
    fn rotates_prefers_and_rests() {
        let pool = Pool::default();
        let keys = vec![key("a"), key("b"), key("c")];
        let firsts: Vec<String> = (0..6).map(|_| pool.order(keys.clone(), None)[0].label.clone()).collect();
        assert_eq!(firsts, ["a", "b", "c", "a", "b", "c"], "yuk teng taqsimlanadi");
        assert_eq!(pool.order(keys.clone(), keys[2].id)[0].label, "c");
        pool.penalize(&keys[2], Failure::RateLimited);
        let o = pool.order(keys.clone(), keys[2].id);
        assert_eq!(labels(&o)[2], "c", "dam olayotgan kalit oxirida");
        pool.recovered(&keys[2]);
        assert_eq!(pool.order(keys.clone(), keys[2].id)[0].label, "c");
    }

    #[tokio::test]
    async fn failed_key_hands_over_to_the_next() {
        let pool = Pool::default();
        let keys = vec![key("bad"), key("good")];
        let (i, v) = failover(&pool, &keys, 0, |k| async move {
            if k.label == "bad" {
                Err(llm::Error { kind: Failure::InvalidKey, status: Some(401), detail: String::new() })
            } else {
                Ok(k.label)
            }
        })
        .await
        .unwrap();
        assert_eq!((i, v.as_str()), (1, "good"));
        assert_eq!(pool.order(keys.clone(), None)[0].label, "good");

        let all_bad = failover(&pool, &keys, 0, |_| async {
            Err::<(), _>(llm::Error { kind: Failure::InvalidKey, status: Some(401), detail: "yaroqsiz".into() })
        })
        .await;
        assert_eq!(all_bad.unwrap_err().detail, "yaroqsiz");
    }
}
