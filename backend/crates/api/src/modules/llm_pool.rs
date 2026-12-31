//! AI kalitlar navbati: kiritilgan hamma kalit bir barakaga ishlaydi.
//!
//! - har murojaat eng bo'sh (ustida eng kam so'rov turgan) kalitga boradi; teng bo'lsa paneldagi tartibda birinchisiga.
//!   Shunda parallel so'rovlar hamma kalitga bo'linadi, yakka so'rov esa egasi birinchi qo'ygan kalitga tushadi;
//! - kalit xato bersa (limit, uzilish, yaroqsiz kalit) so'rov darhol keyingisiga o'tadi;
//! - xato bergan kalit bir muddat "dam oladi" — navbat oxiriga tushadi, lekin boshqasi bo'lmasa baribir sinaladi.
//!
//! Doira: admin (tenant) kalitlari faqat o'sha markazga; ommaviy chat va fon vazifalari faqat owner'ning umumiy
//! kalitlarini ishlatadi.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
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
    resting: Mutex<HashMap<Uuid, Instant>>,
    /// Kalit ustida hozir bajarilayotgan so'rovlar soni
    busy: Mutex<HashMap<Uuid, usize>>,
}

/// Kalit band ekanining belgisi: tashlanganda (so'rov tugasa yoki bekor qilinsa) kalit bo'shaydi
pub struct Lease<'a> {
    pool: &'a Pool,
    id: Option<Uuid>,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        let Some(id) = self.id else { return };
        let mut busy = self.pool.busy.lock().unwrap();
        if let Some(n) = busy.get_mut(&id) {
            *n -= 1;
            if *n == 0 {
                busy.remove(&id);
            }
        }
    }
}

fn rest_time(kind: Failure) -> Duration {
    Duration::from_secs(match kind {
        Failure::RateLimited => 60,
        Failure::InvalidKey | Failure::ModelNotFound => 3600,
        Failure::Unavailable | Failure::Network | Failure::Provider => 20,
    })
}

impl Pool {
    /// Navbat tartibi: bo'shlari oldinda, teng bandlikda tanlangan kalit (bo'lsa) birinchi; dam olayotganlari oxirida
    fn order(&self, mut keys: Vec<ChatLlm>, preferred: Option<Uuid>) -> Vec<ChatLlm> {
        let resting = self.resting.lock().unwrap();
        let busy = self.busy.lock().unwrap();
        let now = Instant::now();
        keys.sort_by_key(|k| {
            let rests = k.id.is_some_and(|id| resting.get(&id).is_some_and(|until| *until > now));
            let load = k.id.and_then(|id| busy.get(&id).copied()).unwrap_or(0);
            (rests, load, preferred.is_some() && k.id != preferred)
        });
        keys
    }

    /// Sinalmaganlar ichidan eng bo'shini tanlab, band deb belgilaydi (bitta qulf ostida — ikki so'rov
    /// bir vaqtda bitta bo'sh kalitni olib qo'ymaydi). Teng bo'lsa `start` dan keyingisi.
    fn take(&self, keys: &[ChatLlm], start: usize, tried: &[bool]) -> Option<(usize, Lease<'_>)> {
        let resting = self.resting.lock().unwrap();
        let mut busy = self.busy.lock().unwrap();
        let now = Instant::now();
        let i = (0..keys.len()).filter(|i| !tried[*i]).min_by_key(|&i| {
            let id = keys[i].id;
            let rests = id.is_some_and(|id| resting.get(&id).is_some_and(|until| *until > now));
            let load = id.and_then(|id| busy.get(&id).copied()).unwrap_or(0);
            (rests, load, (i + keys.len() - start % keys.len()) % keys.len())
        })?;
        if let Some(id) = keys[i].id {
            *busy.entry(id).or_default() += 1;
        }
        Some((i, Lease { pool: self, id: keys[i].id }))
    }

    /// `failover`siz o'zi so'rov yuboradigan joylar uchun
    pub fn lease(&self, key: &ChatLlm) -> Lease<'_> {
        if let Some(id) = key.id {
            *self.busy.lock().unwrap().entry(id).or_default() += 1;
        }
        Lease { pool: self, id: key.id }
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

/// Har urinishda eng bo'sh kalitni oladi (teng bo'lsa `start` dan boshlab) va hammasini sinaydi; hammasi vaqtinchalik xato bersa 3 soniyadan keyin yana bir aylanadi.
/// Muvaffaqiyatli kalitning indeksini ham qaytaradi.
pub async fn failover<T, F, Fut>(pool: &Pool, keys: &[ChatLlm], start: usize, call: F) -> Result<(usize, T), llm::Error>
where
    F: Fn(ChatLlm) -> Fut,
    Fut: Future<Output = Result<T, llm::Error>>,
{
    let mut last = llm::Error { kind: Failure::InvalidKey, status: None, detail: "AI kaliti yo'q".into() };
    for round in 0..2 {
        let mut transient = false;
        let mut tried = vec![false; keys.len()];
        while let Some((i, _lease)) = pool.take(keys, start, &tried) {
            tried[i] = true;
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
    fn keeps_priority_prefers_and_rests() {
        let pool = Pool::default();
        let keys = vec![key("a"), key("b"), key("c")];
        assert_eq!(labels(&pool.order(keys.clone(), None)), ["a", "b", "c"], "bo'sh paytda paneldagi tartib");
        assert_eq!(pool.order(keys.clone(), keys[2].id)[0].label, "c");
        pool.penalize(&keys[2], Failure::RateLimited);
        let o = pool.order(keys.clone(), keys[2].id);
        assert_eq!(labels(&o)[2], "c", "dam olayotgan kalit oxirida");
        pool.recovered(&keys[2]);
        assert_eq!(pool.order(keys.clone(), keys[2].id)[0].label, "c");
    }

    #[tokio::test]
    async fn parallel_requests_spread_over_free_keys() {
        let pool = Pool::default();
        let keys = vec![key("a"), key("b"), key("c")];
        // Uch parallel so'rov, hammasi bitta `start` bilan — baribir uch xil kalit
        let call = |k: ChatLlm| async move {
            tokio::time::sleep(Duration::from_millis(30)).await;
            Ok::<_, llm::Error>(k.label)
        };
        let (a, b, c) = tokio::join!(failover(&pool, &keys, 0, call), failover(&pool, &keys, 0, call), failover(&pool, &keys, 0, call));
        let got = [a.unwrap().1, b.unwrap().1, c.unwrap().1];
        assert_eq!(got, ["a", "b", "c"]);
        assert!(pool.busy.lock().unwrap().is_empty(), "so'rov tugagach kalitlar bo'shaydi");

        // Band kalit navbatda orqaga o'tadi, tanlangan (afzal) bo'lsa ham
        let held = pool.lease(&keys[0]);
        assert_ne!(pool.order(keys.clone(), keys[0].id)[0].label, "a");
        assert_eq!(failover(&pool, &keys, 0, |k| async move { Ok::<_, llm::Error>(k.label) }).await.unwrap().1, "b");
        drop(held);
        assert_eq!(pool.order(keys.clone(), keys[0].id)[0].label, "a");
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
