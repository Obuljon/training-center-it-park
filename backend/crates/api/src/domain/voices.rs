//! Dars audiosi ovozlari katalogi (edge-tts "Neural" ovozlari) va tanlangan ovozlar imzosi.
//!
//! Imzo audio hash'iga qo'shiladi: ovoz o'zgarsa audio qayta yaratiladi. Standart ovozlarda imzo yo'q —
//! shuning uchun ovoz tanlanmagan (eski) audiolar o'z kuchida qoladi.

use serde::Serialize;

pub const LANGS: [&str; 3] = ["uz", "en", "ru"];

/// Standart ovozlar (`tts/render.py` dagi `DEFAULT_VOICES` bilan bir xil)
pub const DEFAULTS: [(&str, &str); 3] =
    [("uz", "uz-UZ-MadinaNeural"), ("en", "en-US-AriaNeural"), ("ru", "ru-RU-SvetlanaNeural")];

#[derive(Debug, Serialize)]
pub struct Voice {
    pub id: &'static str,
    pub lang: &'static str,
    /// female | male
    pub gender: &'static str,
    /// Xususiyat kalitlari (panel tarjima qiladi): clear, warm, friendly, expressive, authoritative, ...
    pub tags: &'static [&'static str],
}

const fn v(id: &'static str, lang: &'static str, gender: &'static str, tags: &'static [&'static str]) -> Voice {
    Voice { id, lang, gender, tags }
}

/// Microsoft Edge ovozlari. O'zbek va rus tilida faqat ikkitadan ovoz mavjud.
pub const CATALOG: &[Voice] = &[
    v("uz-UZ-MadinaNeural", "uz", "female", &["friendly", "positive"]),
    v("uz-UZ-SardorNeural", "uz", "male", &["friendly", "positive"]),
    v("en-US-EmmaNeural", "en", "female", &["clear", "cheerful", "conversational"]),
    v("en-US-AvaNeural", "en", "female", &["expressive", "caring", "friendly"]),
    v("en-US-AriaNeural", "en", "female", &["positive", "confident"]),
    v("en-US-JennyNeural", "en", "female", &["friendly", "comforting"]),
    v("en-US-MichelleNeural", "en", "female", &["friendly", "pleasant"]),
    v("en-GB-HollieNeural", "en", "female", &["friendly", "positive", "british"]),
    v("en-US-AndrewNeural", "en", "male", &["warm", "confident", "honest"]),
    v("en-US-BrianNeural", "en", "male", &["approachable", "casual", "sincere"]),
    v("en-US-ChristopherNeural", "en", "male", &["reliable", "authoritative"]),
    v("en-US-EricNeural", "en", "male", &["rational"]),
    v("en-US-GuyNeural", "en", "male", &["passionate"]),
    v("en-GB-OliverNeural", "en", "male", &["friendly", "positive", "british"]),
    v("ru-RU-SvetlanaNeural", "ru", "female", &["friendly", "positive"]),
    v("ru-RU-DmitryNeural", "ru", "male", &["friendly", "positive"]),
];

pub fn is_valid(lang: &str, voice: &str) -> bool {
    CATALOG.iter().any(|c| c.lang == lang && c.id == voice)
}

pub fn default_for(lang: &str) -> &'static str {
    DEFAULTS.iter().find(|(l, _)| *l == lang).map(|(_, v)| *v).unwrap_or("uz-UZ-MadinaNeural")
}

/// Har til uchun amaldagi ovoz
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Voices {
    pub uz: String,
    pub en: String,
    pub ru: String,
}

impl Default for Voices {
    fn default() -> Self {
        Self { uz: default_for("uz").into(), en: default_for("en").into(), ru: default_for("ru").into() }
    }
}

impl Voices {
    /// Saqlangan `(til, ovoz)` qatorlaridan; noma'lum yoki katalogda yo'q ovoz e'tiborga olinmaydi
    pub fn from_rows(rows: &[(String, String)]) -> Self {
        let mut out = Self::default();
        for (lang, voice) in rows {
            if !is_valid(lang, voice) {
                continue;
            }
            match lang.as_str() {
                "uz" => out.uz = voice.clone(),
                "en" => out.en = voice.clone(),
                "ru" => out.ru = voice.clone(),
                _ => {}
            }
        }
        out
    }

    /// Audio hash'iga qo'shiladigan imzo. Hammasi standart bo'lsa — `None` (eski audiolar o'zgarmaydi).
    pub fn signature(&self) -> Option<String> {
        (*self != Self::default()).then(|| format!("uz={};en={};ru={}", self.uz, self.en, self.ru))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_consistent() {
        for c in CATALOG {
            assert!(c.id.starts_with(&format!("{}-", c.lang)), "{} tilga mos emas", c.id);
            assert!(c.id.ends_with("Neural"));
            assert!(["female", "male"].contains(&c.gender));
        }
        for lang in LANGS {
            assert!(is_valid(lang, default_for(lang)), "{lang}: standart ovoz katalogda bo'lishi shart");
            assert!(CATALOG.iter().filter(|c| c.lang == lang).count() >= 2, "{lang}: tanlov kerak");
        }
        let mut ids: Vec<_> = CATALOG.iter().map(|c| c.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len(), "ovoz ikki marta yozilgan");
    }

    #[test]
    fn signature_exists_only_for_custom_voices() {
        assert_eq!(Voices::default().signature(), None, "standart — eski hash saqlanadi");
        let rows = vec![("en".to_string(), "en-US-EmmaNeural".to_string())];
        let v = Voices::from_rows(&rows);
        assert_eq!(v.en, "en-US-EmmaNeural");
        assert_eq!(v.uz, default_for("uz"));
        assert_eq!(v.signature().as_deref(), Some("uz=uz-UZ-MadinaNeural;en=en-US-EmmaNeural;ru=ru-RU-SvetlanaNeural"));
        // Katalogda yo'q yoki tilga mos kelmaydigan ovoz e'tiborga olinmaydi
        let bad = vec![("en".to_string(), "uz-UZ-SardorNeural".to_string()), ("xx".to_string(), "a".to_string())];
        assert_eq!(Voices::from_rows(&bad), Voices::default());
    }
}
