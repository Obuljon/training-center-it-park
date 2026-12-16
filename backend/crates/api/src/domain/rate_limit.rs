//! Oddiy sirpanuvchi oyna (sliding window) limiter: kalit (`ip:…`, `s:…`) bo'yicha oxirgi `window`
//! ichidagi so'rovlar soni `limit` dan oshmasin. Xotirada ishlaydi — bitta API nusxasi uchun yetarli;
//! bir nechta nusxa bo'lsa, reverse proxy darajasida ham limit qo'ying.

use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

pub struct RateLimiter {
    limit: u32,
    window: Duration,
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

/// Xotira o'smasligi uchun: shuncha kalitdan oshsa, bo'sh/eskirganlari tozalanadi
const SWEEP_AT: usize = 10_000;

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window, hits: Mutex::new(HashMap::new()) }
    }

    /// Barcha kalitlar uchun bittadan urinish yoziladi, faqat hammasi limit ichida bo'lsa.
    /// `false` — limit oshgan (hech narsa yozilmaydi).
    pub fn check(&self, keys: &[&str]) -> bool {
        self.check_at(keys, Instant::now())
    }

    pub fn check_at(&self, keys: &[&str], now: Instant) -> bool {
        let mut map = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > SWEEP_AT {
            map.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < self.window));
        }
        for k in keys {
            if let Some(q) = map.get_mut(*k) {
                while q.front().is_some_and(|t| now.duration_since(*t) >= self.window) {
                    q.pop_front();
                }
                if q.len() >= self.limit as usize {
                    return false;
                }
            }
        }
        for k in keys {
            map.entry((*k).to_string()).or_default().push_back(now);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_per_key_and_window() {
        let rl = RateLimiter::new(3, Duration::from_secs(60));
        let t0 = Instant::now();
        for _ in 0..3 {
            assert!(rl.check_at(&["ip:1", "s:a"], t0));
        }
        assert!(!rl.check_at(&["ip:1", "s:a"], t0), "4-chi so'rov rad etiladi");
        // Boshqa IP, lekin o'sha sessiya — baribir rad (sessiya limiti)
        assert!(!rl.check_at(&["ip:2", "s:a"], t0));
        // Boshqa IP va boshqa sessiya — ruxsat
        assert!(rl.check_at(&["ip:2", "s:b"], t0));
        // Oyna o'tgach — yana ruxsat
        assert!(rl.check_at(&["ip:1", "s:a"], t0 + Duration::from_secs(61)));
    }

    #[test]
    fn rejected_request_is_not_counted() {
        let rl = RateLimiter::new(1, Duration::from_secs(60));
        let t0 = Instant::now();
        assert!(rl.check_at(&["ip:1", "s:a"], t0));
        // ip:1 to'lgan — s:b ga ham yozilmasligi kerak
        assert!(!rl.check_at(&["ip:1", "s:b"], t0));
        assert!(rl.check_at(&["ip:9", "s:b"], t0));
    }
}
