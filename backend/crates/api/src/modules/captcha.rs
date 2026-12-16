//! Rasmli captcha (5 belgi): panelga kirish, login/parolni yangilash va landing ariza formasi uchun.
//!
//! - `GET /api/captcha` → `{ id, image }` (image — `data:image/png;base64,...`)
//! - Himoyalangan so'rov `captcha_id` + `captcha` maydonlarini yuboradi.
//! - Javob bazada saqlanadi (bir nechta API nusxasi bilan ham ishlaydi), 5 daqiqa amal qiladi
//!   va **bir marta** ishlatiladi: tekshirilganda (to'g'ri yoki noto'g'ri) darhol o'chiriladi.
//!   Shu sababli parolni terib ko'rish (brute force) har urinishda yangi captcha yechishni talab qiladi.

use axum::{Json, extract::State};
use captcha::{
    Captcha,
    filters::{Dots, Noise, Wave},
};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

/// Bir-biriga o'xshash belgilar olib tashlangan: 0/o, 1/l/i, 9/g/q, j
const ALPHABET: &str = "abcdefhkmnprstuvwxyz2345678";
pub const CAPTCHA_LEN: u32 = 5;
/// Bir vaqtda faol captcha'lar chegarasi (oddiy DoS himoyasi)
const MAX_ACTIVE: i64 = 20_000;

#[derive(Serialize)]
pub struct CaptchaResponse {
    pub id: Uuid,
    pub image: String,
    pub length: u32,
}

/// (javob, base64 PNG). Sinxron: `Captcha` turi `Send` emas, shuning uchun `await` dan oldin tugatiladi.
fn generate() -> Option<(String, String)> {
    let alphabet: Vec<char> = ALPHABET.chars().collect();
    let mut c = Captcha::new();
    c.set_chars(&alphabet)
        .add_chars(CAPTCHA_LEN)
        .apply_filter(Noise::new(0.08))
        .apply_filter(Wave::new(1.6, 18.0).horizontal())
        .apply_filter(Wave::new(1.2, 22.0).vertical())
        .view(240, 90)
        .apply_filter(Dots::new(4).min_radius(2).max_radius(4));
    let answer = c.chars_as_string();
    let png = c.as_base64()?;
    Some((answer, png))
}

pub async fn create(State(st): State<AppState>) -> AppResult<Json<CaptchaResponse>> {
    let active: i64 = sqlx::query_scalar("SELECT count(*) FROM captchas WHERE expires_at > now()")
        .fetch_one(&st.db)
        .await?;
    if active >= MAX_ACTIVE {
        // Eskilarini tozalab, yana bir bor tekshiramiz
        sqlx::query("DELETE FROM captchas WHERE expires_at < now()")
            .execute(&st.db)
            .await?;
        return Err(AppError::Conflict(
            "Juda ko'p so'rov — birozdan keyin urinib ko'ring".into(),
        ));
    }
    let (answer, png) = generate().ok_or_else(|| AppError::Other(anyhow::anyhow!("captcha yaratilmadi")))?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO captchas (answer) VALUES ($1) RETURNING id")
        .bind(&answer)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(CaptchaResponse {
        id,
        image: format!("data:image/png;base64,{png}"),
        length: CAPTCHA_LEN,
    }))
}

/// Foydalanuvchi kiritgan javobni solishtirish uchun: katta-kichik harf va bo'shliqlar ahamiyatsiz
pub fn normalize(answer: &str) -> String {
    answer
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Captcha'ni tekshiradi va (natijadan qat'i nazar) o'chiradi.
pub async fn verify(st: &AppState, id: Option<Uuid>, answer: Option<&str>) -> AppResult<()> {
    let (Some(id), Some(answer)) = (id, answer.filter(|a| !a.trim().is_empty())) else {
        return Err(AppError::Captcha("Rasmdagi belgilarni kiriting"));
    };
    let row: Option<(String, bool)> =
        sqlx::query_as("DELETE FROM captchas WHERE id = $1 RETURNING answer, expires_at > now()")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    match row {
        None | Some((_, false)) => Err(AppError::Captcha("Captcha eskirgan — yangisini kiriting")),
        Some((expected, true)) if normalize(&expected) == normalize(answer) => Ok(()),
        Some(_) => Err(AppError::Captcha("Rasmdagi belgilar noto'g'ri kiritildi")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_five_chars_from_alphabet() {
        for _ in 0..20 {
            let (answer, png) = generate().unwrap();
            assert_eq!(answer.chars().count(), CAPTCHA_LEN as usize);
            assert!(answer.chars().all(|c| ALPHABET.contains(c)), "{answer}");
            assert!(png.len() > 1000);
        }
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize(" AB 3k7 "), "ab3k7");
        assert_eq!(normalize("ab3k7"), normalize("AB3K7"));
    }
}
