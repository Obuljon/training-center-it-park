//! API kalitlarini shifrlash (AES-256-GCM) va olish.
//!
//! Bazada: `nonce(12 bayt) || ciphertext`. Asosiy kalit — `SECRETS_KEY` (yo'q bo'lsa `JWT_SECRET`) ning SHA-256'i.
//! `provider` AAD sifatida bog'lanadi: bir provayderning shifrini boshqasining qatoriga ko'chirib bo'lmaydi.

use aes_gcm::{
    Aes256Gcm, Key, Nonce,
    aead::{Aead, AeadCore, KeyInit, OsRng, Payload},
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::state::AppState;

pub const ANTHROPIC: &str = "anthropic";
/// Sun'iy intellekt provayderlari (AI agentlar uchun)
pub const PROVIDERS: &[&str] = &[ANTHROPIC, "openai", "gemini", "mistral", "deepseek", "groq"];

pub fn master_key(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

pub fn encrypt(master: &[u8; 32], provider: &str, plain: &str) -> anyhow::Result<Vec<u8>> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(master));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let ct = cipher
        .encrypt(&nonce, Payload { msg: plain.as_bytes(), aad: provider.as_bytes() })
        .map_err(|_| anyhow::anyhow!("shifrlashda xato"))?;
    let mut out = nonce.to_vec();
    out.extend(ct);
    Ok(out)
}

pub fn decrypt(master: &[u8; 32], provider: &str, data: &[u8]) -> anyhow::Result<String> {
    anyhow::ensure!(data.len() > 12, "shifrlangan qiymat buzilgan");
    let (nonce, ct) = data.split_at(12);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(master));
    let plain = cipher
        .decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad: provider.as_bytes() })
        .map_err(|_| anyhow::anyhow!("kalitni ochib bo'lmadi (SECRETS_KEY o'zgargan bo'lishi mumkin)"))?;
    Ok(String::from_utf8(plain)?)
}

/// Kalit boshlanishidan provayderni aniq taniydi (faqat ishonchli prefikslar; boshqalar — `None`).
/// Kalit noto'g'ri provayder ostida saqlanib qolmasligi uchun tekshiruvda ishlatiladi.
pub fn guess_provider(key: &str) -> Option<&'static str> {
    let k = key.trim();
    if k.starts_with("gsk_") {
        Some("groq")
    } else if k.starts_with("sk-ant-") {
        Some(ANTHROPIC)
    } else if k.starts_with("AIza") {
        Some("gemini")
    } else {
        None
    }
}

/// Saqlangan kalitning ochilgan qiymati
pub struct Resolved {
    pub key: String,
}

/// Kalitni topadi: avval berilgan tenant'niki (default, bo'lmasa eng yangisi), bo'lmasa owner'ning umumiy kaliti.
/// Ochib bo'lmasa (asosiy kalit almashgan) — `None` va log'ga ogohlantirish.
pub async fn resolve(st: &AppState, tenant: Option<Uuid>, provider: &str) -> Option<Resolved> {
    let row: Option<(Vec<u8>,)> = sqlx::query_as(
        "SELECT secret FROM api_keys
         WHERE provider = $1 AND (tenant_id = $2 OR tenant_id IS NULL)
         ORDER BY (tenant_id IS NULL), is_default DESC, updated_at DESC LIMIT 1",
    )
    .bind(provider)
    .bind(tenant)
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten();
    let (secret,) = row?;
    match decrypt(&st.cfg.secrets_key, provider, &secret) {
        Ok(key) => Some(Resolved { key }),
        Err(e) => {
            tracing::warn!(provider, error = %e, "saqlangan API kalitni ochib bo'lmadi");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_aad() {
        let m = master_key("sir");
        let enc = encrypt(&m, ANTHROPIC, "sk-ant-123456").unwrap();
        assert!(!enc.windows(6).any(|w| w == b"sk-ant"), "ochiq matn ko'rinmasin");
        assert_eq!(decrypt(&m, ANTHROPIC, &enc).unwrap(), "sk-ant-123456");
        assert!(decrypt(&m, "openai", &enc).is_err(), "boshqa provayder AAD'si");
        assert!(decrypt(&master_key("boshqa"), ANTHROPIC, &enc).is_err());
        assert_ne!(enc, encrypt(&m, ANTHROPIC, "sk-ant-123456").unwrap(), "nonce har safar yangi");
    }
}
