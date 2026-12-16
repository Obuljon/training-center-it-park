//! Shaxsiy ma'lumotni yashirish: matndagi telefon raqamlarini (9+ raqam — narxlar 8 xonagacha bo'ladi, bo'sh joy, `-`, `(`, `)`, `+`
//! bilan) `[telefon]` bilan almashtiradi. Chat xabarlari bazaga, log'ga va LLM'ga shu holda boradi.

pub const PHONE_MASK: &str = "[telefon]";

pub fn redact_phones(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || (matches!(c, '+' | '(') && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit())) {
            // Raqamlar ketma-ketligini ajratgichlar bilan birga o'qiymiz
            let mut j = i;
            let mut digits = 0;
            let mut last_digit = i;
            while j < chars.len() {
                let d = chars[j];
                if d.is_ascii_digit() {
                    digits += 1;
                    last_digit = j;
                } else if !(matches!(d, ' ' | '-' | '(' | ')' | '.') || (d == '+' && j == i)) {
                    break;
                }
                j += 1;
            }
            if digits >= 9 {
                out.push_str(PHONE_MASK);
                i = last_digit + 1;
                continue;
            }
            out.extend(&chars[i..=last_digit.max(i)]);
            i = last_digit.max(i) + 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_phone_numbers() {
        assert_eq!(redact_phones("Raqamim +998 90 123-45-67, qo'ng'iroq qiling"), "Raqamim [telefon], qo'ng'iroq qiling");
        assert_eq!(redact_phones("tel: (90)1234567"), "tel: [telefon]");
        assert_eq!(redact_phones("901234567"), "[telefon]");
    }

    #[test]
    fn keeps_short_numbers() {
        assert_eq!(redact_phones("Narxi 800 000 so'm"), "Narxi 800 000 so'm");
        assert_eq!(redact_phones("2026-yil, 3 oy"), "2026-yil, 3 oy");
        assert_eq!(redact_phones("1 200 000 so'm"), "1 200 000 so'm");
        assert_eq!(redact_phones("salom"), "salom");
    }
}
