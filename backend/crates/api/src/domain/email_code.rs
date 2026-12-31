//! Email kodlari va zaxira kodlar: yaratish, xeshlash, manzilni tekshirish va yashirish (bazasiz).

use argon2::password_hash::rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// 6 xonali kod (boshidagi nollar bilan)
pub fn new_code() -> String {
    format!("{:06}", OsRng.next_u32() % 1_000_000)
}

/// `XXXXX-XXXXX` ko'rinishidagi zaxira kod; chalkash belgilar (0/o, 1/l/i) ishlatilmaydi
pub fn new_backup_code() -> String {
    const SET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut s: String = (0..10).map(|_| SET[(OsRng.next_u32() as usize) % SET.len()] as char).collect();
    s.insert(5, '-');
    s
}

/// Foydalanuvchi kiritgan kodni bir xil ko'rinishga keltiradi (bo'shliq, chiziqcha, katta harf)
pub fn normalize(code: &str) -> String {
    code.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_lowercase()
}

/// Server kaliti bilan xesh: baza o'g'irlansa ham 6 xonali kodni tanlab topib bo'lmaydi
pub fn hash(key: &[u8; 32], person: Uuid, code: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(key);
    h.update(person.as_bytes());
    h.update(normalize(code).as_bytes());
    h.finalize().to_vec()
}

pub fn clean_email(raw: &str) -> Option<String> {
    let e = raw.trim().to_lowercase();
    let (user, host) = e.split_once('@')?;
    let ok = e.len() <= 254
        && !user.is_empty()
        && user.chars().all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c))
        && host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    ok.then_some(e)
}

/// `ab***@gmail.com`
pub fn mask(email: &str) -> String {
    match email.split_once('@') {
        Some((user, host)) => format!("{}***@{host}", user.chars().take(2).collect::<String>()),
        None => "***".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes() {
        let c = new_code();
        assert_eq!(c.len(), 6);
        assert!(c.chars().all(|x| x.is_ascii_digit()));
        let b = new_backup_code();
        assert_eq!((b.len(), normalize(&b).len()), (11, 10));
        let key = [7u8; 32];
        let id = Uuid::new_v4();
        assert_eq!(hash(&key, id, "AB cde-12345"), hash(&key, id, "abcde12345"));
        assert_ne!(hash(&key, id, "123456"), hash(&key, Uuid::new_v4(), "123456"));
    }

    #[test]
    fn emails() {
        assert_eq!(clean_email(" Ali.V@Gmail.com ").as_deref(), Some("ali.v@gmail.com"));
        for bad in ["ali", "@gmail.com", "a@b", "a b@gmail.com", "a@gmail.com\r\nBcc: x@y.z", "a@.com"] {
            assert!(clean_email(bad).is_none(), "{bad}");
        }
        assert_eq!(mask("alisher@gmail.com"), "al***@gmail.com");
    }
}
