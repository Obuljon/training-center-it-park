//! Dars audiosi uchun sof mantiq (DB va tarmoqsiz): matnni tayyorlash, mazmun hash'i, AI javobini tahlil qilish.
//!
//! AI faqat "asosiy tildan farq qiladigan so'z va iboralar" ro'yxatini beradi; matnning o'zi hech qachon
//! o'zgarmaydi. Ro'yxatdagi har bir ibora matnda aynan topilishi tekshiriladi — uydirma iboralar tashlab yuboriladi.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Ovoz yoki o'qish qoidalari o'zgarganda oshiriladi: eski audiolar "yaratilmagan" ko'rinadi va qayta yaratiladi
pub const PIPELINE: &str = "v1";
/// Bir AI so'rovi uchun matn bo'lagi (belgi)
pub const CHUNK_CHARS: usize = 3500;
const MAX_OTHERS: usize = 3000;
const MAX_PHRASE_CHARS: usize = 300;

pub const LANGS: [&str; 5] = ["uz", "en", "ru", "tr", "ko"];

/// Kursda o'rgatiladigan tillar (o'zbekchadan tashqari)
pub const STUDY_LANGS: [(&str, &str); 4] = [("en", "English"), ("ru", "Russian"), ("tr", "Turkish"), ("ko", "Korean")];

/// AI ko'rsatmasiga qo'shiladigan kurs tili haqida qator (til kursi bo'lmasa — bo'sh)
pub fn course_hint(study: Option<&str>) -> String {
    let name = STUDY_LANGS.iter().find(|(code, _)| Some(*code) == study).map(|(code, name)| (*code, *name));
    name.map_or_else(String::new, |(code, name)| {
        format!("\nThis is a {name} language course for Uzbek speakers: the foreign words and examples in its lessons are {name} ({{{code}:...}}).")
    })
}

pub const ANALYST_SYSTEM: &str = "You prepare lesson text for a text-to-speech system that reads each language with a native voice.\n\
Decide the MAIN language of the text (the language most of it is written in): \"uz\" (Uzbek, written in Latin script), \"en\", \"ru\", \"tr\" (Turkish) or \"ko\" (Korean).\n\
Then list every word or phrase that is written in a language DIFFERENT from the main one, so it can be read with the right voice.\n\
Rules:\n\
- Copy each phrase EXACTLY as it appears in the text (same letters, case, punctuation inside the phrase). Never translate, fix or invent.\n\
- Uzbek is written in Latin script, so English words in Latin script must be listed too: technical terms (JavaScript, Node.js, HTTP, variable, function, print), product and library names, identifiers, versions like ES6 or HTTP/2, and whole English sentences or examples.\n\
- Join neighbouring words of the same language into ONE phrase (\"JavaScript environment\", not two entries). Leave out punctuation at the edges, and leave out Uzbek suffixes (for \"Node.js'da\" list \"Node.js\").\n\
- Do not list plain numbers, and do not list words that are in the main language.\n\
- Each phrase must be at most 300 characters.\n\
Answer with JSON only, no explanations: {\"main\":\"uz|en|ru|tr|ko\",\"others\":[{\"t\":\"<phrase>\",\"l\":\"en|uz|ru|tr|ko\"}]}";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Other {
    pub text: String,
    pub lang: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    pub main: String,
    pub others: Vec<Other>,
}

/// Til belgisi: `{en:Good morning}`. Belgilangan joy shu tilda, qolgan matn o'zbekcha o'qiladi.
static MARK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\{(uz|en|ru|tr|ko):([^{}]*)\}").unwrap());

pub fn has_marks(text: &str) -> bool {
    MARK.is_match(text)
}

/// Belgilarsiz matn (o'quvchiga ko'rsatiladi)
pub fn strip_marks(text: &str) -> String {
    MARK.replace_all(text, "$2").into_owned()
}

/// Matnda belgilangan iboralar sarlavhada ham uchrasa, u yerda ham belgilanadi
pub fn mark_title(title: &str, content: &str) -> String {
    let mut marks: Vec<(String, &str)> = MARK
        .captures_iter(content)
        .map(|c| (c.get(2).map_or("", |m| m.as_str()).trim().trim_matches(|x: char| !x.is_alphanumeric()).to_string(), c.get(1).map_or("en", |m| m.as_str())))
        .filter(|(p, _)| !p.is_empty())
        .collect();
    marks.sort_by_key(|(p, _)| std::cmp::Reverse(p.chars().count()));
    if marks.is_empty() || has_marks(title) {
        return title.to_string();
    }
    let pattern = marks.iter().map(|(p, _)| regex::escape(p)).collect::<Vec<_>>().join("|");
    let Ok(re) = regex::Regex::new(&format!(r"(?i)\b(?:{pattern})\b")) else { return title.to_string() };
    re.replace_all(title, |c: &regex::Captures| {
        let found = &c[0];
        let lang = marks.iter().find(|(p, _)| p.to_lowercase() == found.to_lowercase()).map_or("en", |m| m.1);
        format!("{{{lang}:{found}}}")
    })
    .into_owned()
}

/// AI javobi faqat belgi qo'ygan bo'lsa `true`: so'zlar va ularning tartibi o'zgarmagan
pub fn same_words(original: &str, marked: &str) -> bool {
    let words = |s: &str| strip_marks(s).split_whitespace().map(str::to_string).collect::<Vec<_>>();
    words(original) == words(marked)
}

/// O'qiladigan matn: sarlavha alohida abzats + dars matni (qator oxiridagi bo'sh joylar va ortiqcha bo'sh qatorlarsiz)
pub fn prepare_text(title: &str, content: &str) -> String {
    let mut body = String::new();
    let mut blank = 0;
    for line in content.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let l = line.trim_end();
        if l.trim().is_empty() {
            blank += 1;
            continue;
        }
        if !body.is_empty() {
            body.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        body.push_str(l);
    }
    let title = title.trim();
    match (title.is_empty(), body.is_empty()) {
        (_, true) => title.to_string(),
        (true, false) => body,
        (false, false) => format!("{title}\n\n{body}"),
    }
}

/// Audio mazmuni: shu hash bir xil bo'lsa audio ham bir xil (fayl nomi ham shu)
#[cfg(test)]
pub fn content_hash(title: &str, content: &str) -> String {
    content_hash_with(title, content, None)
}

/// Xuddi shunday, lekin tanlangan ovozlar imzosi bilan (`Voices::signature`): ovoz almashsa — hash ham almashadi
pub fn content_hash_with(title: &str, content: &str, voices_sig: Option<&str>) -> String {
    let mut h = Sha256::new();
    h.update(PIPELINE.as_bytes());
    h.update(b"\n");
    if let Some(sig) = voices_sig {
        h.update(b"voices:");
        h.update(sig.as_bytes());
        h.update(b"\n");
    }
    h.update(prepare_text(title, content).as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Matnni abzats chegarasida (kerak bo'lsa gap/so'z chegarasida) `max` belgidan oshmaydigan bo'laklarga bo'ladi
pub fn chunks(text: &str, max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let push = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.trim().is_empty() {
            out.push(std::mem::take(cur).trim().to_string());
        }
        cur.clear();
    };
    for par in text.split("\n\n") {
        for piece in split_long(par, max) {
            if !cur.is_empty() && cur.chars().count() + piece.chars().count() + 2 > max {
                push(&mut cur, &mut out);
            }
            if !cur.is_empty() {
                cur.push_str("\n\n");
            }
            cur.push_str(&piece);
        }
    }
    push(&mut cur, &mut out);
    out
}

fn split_long(par: &str, max: usize) -> Vec<String> {
    if par.chars().count() <= max {
        return vec![par.to_string()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in par.split_inclusive(char::is_whitespace) {
        if cur.chars().count() + word.chars().count() > max && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        // bitta so'z limitdan uzun bo'lsa — belgi bo'yicha kesamiz
        let mut w = word;
        while w.chars().count() > max {
            let cut = w.char_indices().nth(max).map(|(i, _)| i).unwrap_or(w.len());
            out.push(w[..cut].to_string());
            w = &w[cut..];
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[derive(Deserialize)]
struct RawAnalysis {
    main: Option<String>,
    others: Option<Vec<RawOther>>,
}

#[derive(Deserialize)]
struct RawOther {
    #[serde(alias = "text")]
    t: Option<String>,
    #[serde(alias = "lang")]
    l: Option<String>,
}

/// AI javobidan JSON'ni ajratib oladi (``` qoplamalari va ortiqcha gaplarga chidamli). Yaroqsiz bo'lsa — `None`.
pub fn parse_analysis(raw: &str) -> Option<Analysis> {
    let (a, b) = (raw.find('{')?, raw.rfind('}')?);
    if b <= a {
        return None;
    }
    let r: RawAnalysis = serde_json::from_str(&raw[a..=b]).ok()?;
    let main = r.main.map(|m| m.trim().to_lowercase()).filter(|m| LANGS.contains(&m.as_str())).unwrap_or_else(|| "uz".into());
    let others = r
        .others
        .unwrap_or_default()
        .into_iter()
        .filter_map(|o| {
            let (text, lang) = (o.t?.trim().to_string(), o.l?.trim().to_lowercase());
            LANGS.contains(&lang.as_str()).then_some(Other { text, lang })
        })
        .collect();
    Some(Analysis { main, others })
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Bo'laklar natijasini birlashtiradi: asosiy til — belgilar bo'yicha ko'pchilik; iboralar — takrorlarsiz,
/// matnda haqiqatan bor va asosiy tilga teng emas.
pub fn merge(parts: &[(usize, Analysis)], full_text: &str) -> Analysis {
    let mut weight = [0usize; LANGS.len()];
    for (chars, a) in parts {
        if let Some(i) = LANGS.iter().position(|l| *l == a.main) {
            weight[i] += chars;
        }
    }
    let main = if weight.iter().all(|w| *w == 0) {
        "uz"
    } else {
        // teng bo'lsa — uz (tartib: uz, en, ru)
        let mut best = 0;
        for i in 1..LANGS.len() {
            if weight[i] > weight[best] {
                best = i;
            }
        }
        LANGS[best]
    };
    let hay = squash(full_text);
    let mut seen = std::collections::HashSet::new();
    let mut others = Vec::new();
    for (_, a) in parts {
        for o in &a.others {
            let key = squash(&o.text);
            let useful = key.chars().any(char::is_alphabetic);
            if key.is_empty()
                || o.text.chars().count() > MAX_PHRASE_CHARS
                || !useful
                || o.lang == main
                || !hay.contains(&key)
                || !seen.insert((key, o.lang.clone()))
            {
                continue;
            }
            others.push(Other { text: o.text.split_whitespace().collect::<Vec<_>>().join(" "), lang: o.lang.clone() });
            if others.len() >= MAX_OTHERS {
                return Analysis { main: main.into(), others };
            }
        }
    }
    Analysis { main: main.into(), others }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_marks() {
        let t = "{en:Good morning} — xayrli tong. {en:Node.js}'da yozamiz.";
        assert!(has_marks(t) && !has_marks("oddiy {matn}"));
        assert_eq!(strip_marks(t), "Good morning — xayrli tong. Node.js'da yozamiz.");
        assert_eq!(mark_title("Good morning darsi, node.js", t), "{en:Good morning} darsi, {en:node.js}");
        assert_eq!(mark_title("Salom", t), "Salom");
        assert!(same_words("Good morning — xayrli tong.", "{en:Good morning} — xayrli tong."));
        assert!(!same_words("Good morning — xayrli tong.", "{en:Good evening} — xayrli tong."));
    }

    #[test]
    fn course_hint_and_new_languages() {
        assert!(course_hint(Some("tr")).contains("{tr:...}") && course_hint(None).is_empty() && course_hint(Some("uz")).is_empty());
        assert_eq!(strip_marks("{ko:안녕} — salom, {tr:merhaba}."), "안녕 — salom, merhaba.");
    }

    #[test]
    fn prepare_text_puts_title_first_and_tidies_lines() {
        let t = prepare_text(" 1-dars ", "Birinchi qator  \r\n\r\n\r\n\r\nIkkinchi abzats\nuchinchi qator\n\n");
        assert_eq!(t, "1-dars\n\nBirinchi qator\n\nIkkinchi abzats\nuchinchi qator");
        assert_eq!(prepare_text("Faqat nom", "  \n "), "Faqat nom");
        assert_eq!(prepare_text("", "matn"), "matn");
    }

    #[test]
    fn hash_is_stable_and_sensitive() {
        let h = content_hash("A", "matn");
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert_eq!(h, content_hash(" A ", "matn  \r\n"), "bo'sh joy farqi hash'ni o'zgartirmaydi");
        assert_ne!(h, content_hash("B", "matn"));
        assert_ne!(h, content_hash("A", "matn2"));
        assert_eq!(h, content_hash_with("A", "matn", None), "ovoz tanlanmagan bo'lsa hash eskicha");
        let e = content_hash_with("A", "matn", Some("en=x"));
        assert_ne!(h, e, "ovoz almashsa audio qayta yaratiladi");
        assert_ne!(e, content_hash_with("A", "matn", Some("en=y")));
    }

    #[test]
    fn chunks_respect_limit_and_lose_nothing() {
        let text = (0..40).map(|i| format!("Bu {i}-abzats, ancha uzun gap bo'lib davom etadi.")).collect::<Vec<_>>().join("\n\n");
        let cs = chunks(&text, 300);
        assert!(cs.len() > 3);
        assert!(cs.iter().all(|c| c.chars().count() <= 300), "{:?}", cs.iter().map(|c| c.chars().count()).collect::<Vec<_>>());
        assert_eq!(cs.join("\n\n"), text);
        // bitta juda uzun abzats va bitta juda uzun so'z
        let long = format!("{} {}", "so'z ".repeat(200), "x".repeat(700));
        let cs = chunks(&long, 300);
        assert!(cs.iter().all(|c| c.chars().count() <= 300));
        assert!(chunks("", 300).is_empty());
    }

    #[test]
    fn parse_analysis_tolerates_wrappers_and_bad_items() {
        let raw = "Mana natija:\n```json\n{\"main\":\"UZ\",\"others\":[{\"t\":\"JavaScript\",\"l\":\"en\"},{\"text\":\"привет\",\"lang\":\"ru\"},{\"t\":\"x\",\"l\":\"fr\"},{\"t\":\"y\"}]}\n```";
        let a = parse_analysis(raw).unwrap();
        assert_eq!(a.main, "uz");
        assert_eq!(a.others, vec![Other { text: "JavaScript".into(), lang: "en".into() }, Other { text: "привет".into(), lang: "ru".into() }]);
        assert!(parse_analysis("javob yo'q").is_none());
        assert!(parse_analysis("{ buzilgan").is_none());
        assert_eq!(parse_analysis("{\"main\":\"xx\"}").unwrap(), Analysis { main: "uz".into(), others: vec![] });
    }

    #[test]
    fn merge_drops_invented_duplicate_and_main_language_phrases() {
        let text = "Node.js texnologiyasi bu JavaScript environment, ya'ni muhit. javascript environment yana.";
        let o = |t: &str, l: &str| Other { text: t.into(), lang: l.into() };
        let a1 = Analysis { main: "uz".into(), others: vec![o("JavaScript environment", "en"), o("Node.js", "en"), o("Python", "en"), o("muhit", "uz"), o("12", "en")] };
        let a2 = Analysis { main: "uz".into(), others: vec![o("javascript  environment", "en"), o("Node.js", "en")] };
        let m = merge(&[(100, a1), (50, a2)], text);
        assert_eq!(m.main, "uz");
        let got: Vec<_> = m.others.iter().map(|x| x.text.as_str()).collect();
        assert_eq!(got, vec!["JavaScript environment", "Node.js"], "uydirma (Python), takror, asosiy til va raqam tashlandi");
    }

    #[test]
    fn merge_main_language_is_weighted_by_chars() {
        let a = |m: &str| Analysis { main: m.into(), others: vec![] };
        assert_eq!(merge(&[(100, a("en")), (3000, a("uz")), (200, a("en"))], "x").main, "uz");
        assert_eq!(merge(&[(3000, a("en")), (100, a("uz"))], "x").main, "en");
        assert_eq!(merge(&[], "x").main, "uz");
    }
}
