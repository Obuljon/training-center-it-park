from numwords import number_words, uz_int, uz_ordinal
from textplan import CodeBlock, Matcher, Other, Sentence, plan, split_sentences, speak_number


def say(tok):
    return {p.lang: p.say for p in tok.parts}


def sent(text, others=(), main="uz"):
    out = plan(text, [Other(t, l) for t, l in others], main)
    assert len(out) == 1 and isinstance(out[0], Sentence)
    return out[0]


def lang_say(s):
    """[(ko'rinadigan so'z, [(til, o'qilishi)...])]"""
    return [(t.text, [(p.lang, p.say) for p in t.parts]) for t in s.tokens]


# ---------- o'zbekcha raqamlar
def test_uz_numbers():
    assert uz_int(0) == "nol"
    assert uz_int(1) == "bir"
    assert uz_int(100) == "yuz"
    assert uz_int(105) == "yuz besh"
    assert uz_int(2024) == "ikki ming yigirma to'rt"
    assert uz_int(12345) == "o'n ikki ming uch yuz qirq besh"
    assert uz_ordinal(1) == "birinchi"
    assert uz_ordinal(2) == "ikkinchi"
    assert uz_ordinal(15) == "o'n beshinchi"
    assert number_words("3.14", "uz") == "uch nuqta bir to'rt"
    assert number_words("3,5", "ru") == "три точка пять"
    assert number_words("3.14", "en") == "three point one four"
    assert number_words("5", "en") == "five"


def test_huge_number_read_digit_by_digit():
    assert number_words("1" + "0" * 15, "en").startswith("one zero")


def test_speak_number_forms():
    assert speak_number("50%", "uz") == "ellik foiz"
    assert speak_number("2024-yil", "uz") == "ikki ming yigirma to'rt yil"
    assert speak_number("15-martda", "uz") == "o'n beshinchi martda"
    assert speak_number("1-dars:", "uz") == "birinchi dars:"
    assert speak_number("ES6", "en") == "ES six"
    assert speak_number("3.", "en") == "three."


# ---------- til qoidalari (foydalanuvchi misollari)
def test_number_in_uz_sentence_stays_uzbek_even_before_english_term():
    s = sent("Node.js'da 1 HTTP uchun modul bor.", [("Node.js", "en"), ("HTTP", "en")])
    got = dict(lang_say(s))
    assert got["Node.js'da"] == [("en", "Node.js"), ("uz", "da")]  # atama ingliz, qo'shimcha uzbek
    assert got["1"] == [("uz", "bir")]
    assert got["HTTP"] == [("en", "HTTP")]


def test_number_after_english_term_is_english():
    s = sent("Python 3 versiyasida dastur tezroq.", [("Python", "en")])
    got = dict(lang_say(s))
    assert got["3"] == [("en", "three")]
    assert got["versiyasida"] == [("uz", "versiyasida")]


def test_number_inside_english_sentence_is_english():
    s = sent("Number 5 is greater than 3.", [("Number 5 is greater than 3", "en")])
    # to'liq ingliz ibora: bu yerda raqamli tokenlar ibora tarkibida, lekin raqam ingliz bo'lishi kerak
    got = dict(lang_say(s))
    assert got["5"][0][0] == "en" and got["5"][0][1] == "five"
    assert got["3."][0] == ("en", "three.")


def test_english_main_language_sentence():
    s = sent("Number 5 is greater than 3.", [], main="en")
    got = dict(lang_say(s))
    assert got["5"] == [("en", "five")]


def test_unit_year_ordinal_in_uzbek():
    s = sent("Bu 2024-yil 15-martda chiqdi va 50% tezroq.")
    got = dict(lang_say(s))
    assert got["2024-yil"] == [("uz", "ikki ming yigirma to'rt yil")]
    assert got["15-martda"] == [("uz", "o'n beshinchi martda")]
    assert got["50%"] == [("uz", "ellik foiz")]


def test_number_between_uzbek_words():
    s = sent("Ular 2 ta function va 3 ta variable yaratdi.", [("function", "en"), ("variable", "en")])
    got = [(t.text, t.parts[0].lang, t.parts[0].say) for t in s.tokens if t.num]
    assert got == [("2", "uz", "ikki"), ("3", "uz", "uch")]


def test_number_between_two_english_terms_is_english():
    s = sent("Masalan, function 2 variable bilan ishlaydi.", [("function", "en"), ("variable", "en")])
    assert dict(lang_say(s))["2"] == [("en", "two")]


def test_term_with_digits_is_part_of_term():
    s = sent("ES6 da 3 ta yangi funksiya qo'shildi.", [("ES6", "en")])
    got = dict(lang_say(s))
    assert got["ES6"] == [("en", "ES six")]
    assert got["3"] == [("uz", "uch")]


def test_multiword_term_kept_together_and_longest_first():
    s = sent("JavaScript environment, ya'ni muhit.", [("JavaScript", "en"), ("JavaScript environment", "en")])
    langs = [t.parts[0].lang for t in s.tokens]
    assert langs[:2] == ["en", "en"] and langs[2] == "uz"


def test_apostrophe_words_are_not_split_unless_term():
    s = sent("O'zgaruvchi qiymatni saqlaydi, ko'ring.", [("variable", "en")])
    assert all(len(t.parts) == 1 and t.parts[0].lang == "uz" for t in s.tokens)


def test_cyrillic_is_russian_automatically():
    s = sent("Сегодня мы изучаем переменные.")
    assert {t.parts[0].lang for t in s.tokens} == {"ru"}


def test_symbols_are_not_spoken():
    s = sent("name = Ali — bu o'zgaruvchi.")
    assert [t.text for t in s.tokens if not t.parts] == ["=", "—"]


# ---------- gaplarga bo'lish
def test_sentence_split_keeps_dotted_terms():
    assert split_sentences("Node.js texnologiyasi bor. Python ham bor.") == ["Node.js texnologiyasi bor.", "Python ham bor."]


def test_short_lines_are_separate_units_long_wrapped_lines_join():
    vocab = "apple — olma\nbanana — banan"
    assert split_sentences(vocab) == ["apple — olma", "banana — banan"]
    long = "Bu juda uzun gap bo'lib, PDF qatorining oxirida uzilib qolgan va davomi keyingi qatorda"
    assert len(long) >= 60
    assert split_sentences(long + "\nkeladi.") == [long + " keladi."]


def test_code_blocks_are_not_spoken():
    doc = plan("Misol:\n\n```js\nconsole.log(1)\n```\n\nTugadi.", [])
    kinds = [type(d).__name__ for d in doc]
    assert kinds == ["Sentence", "CodeBlock", "Sentence"]
    assert isinstance(doc[1], CodeBlock) and "console.log" in doc[1].text


def test_paragraph_index_changes():
    doc = plan("Birinchi gap.\n\nIkkinchi abzats.", [])
    assert [d.para for d in doc] == [0, 1]


def test_matcher_ignores_empty_and_bad_lang():
    m = Matcher([Other("", "en"), Other("x", "zz")])
    assert m.phrases == []


def test_language_marks_win_and_are_hidden():
    text = "{en:Good morning. How are you?} — xayrli tong. {en:Node.js}'da ishlaymiz, on kishi."
    words = [(t.text, [(p.lang, p.say) for p in t.parts]) for s in plan(text, []) for t in s.tokens]
    assert [w for w, _ in words][:3] == ["Good", "morning.", "How"]
    d = dict(words)
    assert d["morning."] == [("en", "morning.")]
    assert d["tong."] == [("uz", "tong.")]
    assert d["Node.js'da"] == [("en", "Node.js"), ("uz", "da")]
    assert d["on"] == [("uz", "on")]
    assert not any(ch in w for w in d for ch in "{}\ue000\ue002")


def test_turkish_and_korean():
    text = "{tr:Kaç yaşındasın?} — yoshing nechada. 안녕하세요 — salom. {ko:3개} bor."
    d = {t.text: [(p.lang, p.say) for p in t.parts] for s in plan(text, []) for t in s.tokens}
    assert d["Kaç"] == [("tr", "Kaç")]
    assert d["안녕하세요"] == [("ko", "안녕하세요")]
    assert d["3개"] == [("ko", "3개")]
    assert d["salom."] == [("uz", "salom.")]
