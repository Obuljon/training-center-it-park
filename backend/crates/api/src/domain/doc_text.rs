//! Yuklangan hujjatdan (PDF, Word .docx, oddiy matn) matn ajratib olish va uni darslarga bo'lish.
//!
//! Fayl turi kengaytmaga emas, **mazmuniga** qarab aniqlanadi (`%PDF`, ZIP ichida `word/document.xml`, UTF-8 matn).
//! Fayl hech qayerda saqlanmaydi va ishga tushirilmaydi — faqat matn o'qiladi.

use std::io::Read;

use quick_xml::{Reader, events::Event};
use regex::Regex;

/// Bitta fayl hajmi (bayt)
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// Word ichidagi `document.xml` ochilgandan keyingi chegarasi (zip-bomba himoyasi)
const MAX_XML_BYTES: u64 = 30 * 1024 * 1024;
/// Ajratilgan matnning umumiy chegarasi (belgi)
pub const MAX_TEXT_CHARS: usize = 500_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Docx,
    Txt,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Pdf => "pdf",
            Kind::Docx => "docx",
            Kind::Txt => "txt",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DocError {
    /// Eski .doc (OLE) yoki boshqa qo'llab-quvvatlanmaydigan format
    Unsupported,
    /// Fayl buzilgan yoki parol bilan himoyalangan
    Unreadable,
    /// Matn qatlami yo'q (masalan, skaner qilingan PDF)
    Empty,
}

pub fn detect(bytes: &[u8]) -> Result<Kind, DocError> {
    if bytes.starts_with(b"%PDF") {
        return Ok(Kind::Pdf);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        return Ok(Kind::Docx); // haqiqiy tekshiruv `extract` ichida (word/document.xml bormi)
    }
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) || bytes.contains(&0) {
        return Err(DocError::Unsupported);
    }
    if std::str::from_utf8(bytes).is_ok() {
        return Ok(Kind::Txt);
    }
    Err(DocError::Unsupported)
}

/// Faylni tahlil qiladi: (tur, tozalangan matn)
pub fn extract(bytes: &[u8]) -> Result<(Kind, String), DocError> {
    let kind = detect(bytes)?;
    let raw = match kind {
        Kind::Txt => String::from_utf8_lossy(bytes).trim_start_matches('\u{feff}').to_string(),
        Kind::Docx => docx_text(bytes)?,
        Kind::Pdf => pdf_text(bytes)?,
    };
    let text = clean(&raw);
    if text.is_empty() {
        return Err(DocError::Empty);
    }
    Ok((kind, text.chars().take(MAX_TEXT_CHARS).collect()))
}

fn pdf_text(bytes: &[u8]) -> Result<String, DocError> {
    // Buzilgan PDF kutubxonada panic keltirishi mumkin — API qulamasin
    std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes))
        .map_err(|_| DocError::Unreadable)?
        .map_err(|_| DocError::Unreadable)
}

fn docx_text(bytes: &[u8]) -> Result<String, DocError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| DocError::Unreadable)?;
    let file = zip.by_name("word/document.xml").map_err(|_| DocError::Unsupported)?;
    let mut xml = Vec::new();
    file.take(MAX_XML_BYTES).read_to_end(&mut xml).map_err(|_| DocError::Unreadable)?;
    let mut reader = Reader::from_reader(xml.as_slice());
    let (mut out, mut in_text) = (String::new(), false);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf).map_err(|_| DocError::Unreadable)? {
            Event::Start(e) if e.name().as_ref() == b"w:t" => in_text = true,
            Event::End(e) => match e.name().as_ref() {
                b"w:t" => in_text = false,
                b"w:p" => out.push('\n'),
                _ => {}
            },
            Event::Empty(e) => match e.name().as_ref() {
                b"w:tab" => out.push('\t'),
                b"w:br" | b"w:cr" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) if in_text => out.push_str(&t.unescape().map_err(|_| DocError::Unreadable)?),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

/// Boshqaruv belgilari, ortiqcha bo'sh joy va ketma-ket bo'sh qatorlarni tozalaydi
fn clean(s: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    let mut blank = 0;
    for l in s.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let l: String = l.chars().filter(|c| !c.is_control() || *c == '\t').collect();
        let l = l.trim_end();
        if l.trim().is_empty() {
            blank += 1;
            if blank <= 1 && !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            blank = 0;
            lines.push(l.to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lesson {
    pub title: String,
    pub content: String,
}

/// Matnni darslarga bo'ladi: "1-dars", "Dars 2: Mavzu", "Lesson 3", "Урок 4" kabi sarlavha qatorlari bo'yicha.
/// Sarlavha topilmasa — butun matn bitta dars (`fallback_title` nomi bilan).
/// Birinchi sarlavhagacha bo'lgan matn (kirish) birinchi darsning boshiga qo'shiladi.
pub fn split_lessons(text: &str, fallback_title: &str) -> Vec<Lesson> {
    let re = Regex::new(
        r"(?i)^\s*(?:\d{1,3}\s*[-–.)]?\s*(?:dars|урок|lesson)|(?:dars|урок|lesson)\s*[-№#:]?\s*\d{1,3})\b\s*[:.\-–—]*\s*(.*)$",
    )
    .unwrap();
    let mut out: Vec<Lesson> = Vec::new();
    let mut intro: Vec<&str> = Vec::new();
    let mut cur: Option<(String, Vec<&str>)> = None;
    for line in text.lines() {
        if let Some(c) = re.captures(line) {
            if let Some((t, body)) = cur.take() {
                out.push(finish(t, &body, out.len() + 1));
            }
            cur = Some((c[1].trim().to_string(), Vec::new()));
        } else if let Some((_, body)) = cur.as_mut() {
            body.push(line);
        } else {
            intro.push(line);
        }
    }
    if let Some((t, body)) = cur.take() {
        out.push(finish(t, &body, out.len() + 1));
    }
    if out.is_empty() {
        return vec![Lesson { title: fallback_title.chars().take(80).collect(), content: text.trim().to_string() }];
    }
    let intro = intro.join("\n").trim().to_string();
    if !intro.is_empty() {
        out[0].content = format!("{intro}\n\n{}", out[0].content).trim().to_string();
    }
    out
}

fn finish(title: String, body: &[&str], no: usize) -> Lesson {
    let title = if title.is_empty() { format!("{no}-dars") } else { title };
    Lesson { title: title.chars().take(120).collect(), content: body.join("\n").trim().to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn docx(paragraphs: &[&str]) -> Vec<u8> {
        let body: String = paragraphs
            .iter()
            .map(|p| format!("<w:p><w:r><w:t xml:space=\"preserve\">{p}</w:t></w:r></w:p>"))
            .collect();
        let xml = format!("<?xml version=\"1.0\"?><w:document xmlns:w=\"x\"><w:body>{body}</w:body></w:document>");
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        z.finish().unwrap();
        buf.into_inner()
    }

    #[test]
    fn detects_by_content_not_extension() {
        assert_eq!(detect(b"%PDF-1.7 ...").unwrap(), Kind::Pdf);
        assert_eq!(detect("Salom, dunyo".as_bytes()).unwrap(), Kind::Txt);
        assert_eq!(detect(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0]), Err(DocError::Unsupported), "eski .doc");
        assert_eq!(detect(&[0x00, 0x01, 0x02, 0xff]), Err(DocError::Unsupported));
    }

    #[test]
    fn reads_docx_paragraphs() {
        let (k, t) = extract(&docx(&["1-dars: Kirish", "HTML nima?", "&amp; teglar"])).unwrap();
        assert_eq!(k, Kind::Docx);
        assert_eq!(t, "1-dars: Kirish\nHTML nima?\n& teglar");
    }

    /// Kichik haqiqiy PDF (xref jadvali bilan), Helvetica matni
    fn pdf(lines: &[&str]) -> Vec<u8> {
        let mut stream = String::from("BT /F1 12 Tf 14 TL 50 700 Td\n");
        for l in lines {
            stream.push_str(&format!("({l}) Tj T*\n"));
        }
        stream.push_str("ET");
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut offsets = vec![];
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for off in offsets {
            out.extend(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF", objs.len() + 1).as_bytes());
        out
    }

    #[test]
    fn reads_real_pdf_and_splits_lessons() {
        let (k, t) = extract(&pdf(&["Lesson 1: Intro", "Hello world", "Lesson 2: Next", "More text"])).unwrap();
        assert_eq!(k, Kind::Pdf);
        let l = split_lessons(&t, "f.pdf");
        assert_eq!(l.len(), 2, "matn: {t:?}");
        assert_eq!(l[0].title, "Intro");
        assert!(l[0].content.contains("Hello world"));
        assert_eq!(l[1].title, "Next");
    }

    #[test]
    fn broken_or_foreign_files_are_rejected_not_crashing() {
        assert_eq!(extract(b"PK\x03\x04garbage").unwrap_err(), DocError::Unreadable);
        assert_eq!(extract(b"%PDF-1.4 buzilgan").unwrap_err(), DocError::Unreadable);
        assert_eq!(extract(b"   \n \n").unwrap_err(), DocError::Empty);
        // boshqa zip (xlsx kabi) — word/document.xml yo'q
        let mut buf = std::io::Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut buf);
        z.start_file("a.txt", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert_eq!(extract(&buf.into_inner()).unwrap_err(), DocError::Unsupported);
    }

    #[test]
    fn splits_by_lesson_headings_in_three_languages() {
        let text = "Kurs haqida\n\n1-dars: HTML asoslari\nTeglar va atributlar\n\nDars 2. CSS\nSelektorlar\nRanglar\nLesson 3\nJS kirish\nУрок 4 - Funksiyalar\nfunction f() {}";
        let l = split_lessons(text, "fayl");
        assert_eq!(l.len(), 4);
        assert_eq!(l[0].title, "HTML asoslari");
        assert!(l[0].content.starts_with("Kurs haqida"), "kirish birinchi darsga qo'shiladi");
        assert!(l[0].content.ends_with("Teglar va atributlar"));
        assert_eq!((l[1].title.as_str(), l[1].content.as_str()), ("CSS", "Selektorlar\nRanglar"));
        assert_eq!(l[2].title, "3-dars", "sarlavhasiz — raqamli nom");
        assert_eq!(l[3].title, "Funksiyalar");
    }

    #[test]
    fn no_headings_means_one_lesson() {
        let l = split_lessons("Oddiy matn\nikkinchi qator", "reja.pdf");
        assert_eq!(l, vec![Lesson { title: "reja.pdf".into(), content: "Oddiy matn\nikkinchi qator".into() }]);
        // "darsda" kabi so'zlar sarlavha emas
        assert_eq!(split_lessons("Bugun darsda HTML o'rganamiz", "f").len(), 1);
    }

    #[test]
    fn cleaning_collapses_blank_lines() {
        assert_eq!(clean("a\r\n\r\n\r\n\r\nb  \n\u{0}c"), "a\n\nb\nc");
    }
}
