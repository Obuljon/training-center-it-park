from speech import clean_for_speech as c


def test_time_colon_not_spoken():
    assert c("soat 12:30 da boshlangan") == "soat 12 30 da boshlangan"
    assert c("в 09:05.") == "в 09 05."


def test_phone_dashes_and_symbols_dropped():
    assert c("+998-90-123-45-67") == "998 90 123 45 67"
    assert c("(90) 123 – 45 / 67") == "90 123 45 67"


def test_quotes_brackets_dropped_but_uzbek_apostrophe_kept():
    assert c("«Frontend» darsi") == "Frontend darsi"
    assert c('"o\'qituvchi" bo\'ladi') == "o'qituvchi bo'ladi"
    assert c("Hurmat bilan, IT Park o'quv markazi.") == "Hurmat bilan, IT Park o'quv markazi."


def test_pause_punctuation_kept_without_spaces_before():
    assert c("Salom , dunyo !!") == "Salom, dunyo!"


def test_only_symbols_is_empty():
    assert not any(ch.isalnum() for ch in c("—  ... ::: ()"))


def test_numbers_are_spoken_as_words_when_lang_given():
    assert c("Qarz 300 000 so'm", "uz") == "Qarz uch yuz ming so'm"
    assert c("debt 1 250 000 UZS", "en") == "debt one million, two hundred and fifty thousand UZS"
    assert "триста тысяч" in c("долг 300 000 сум", "ru")
    assert c("soat 12:30 da", "uz") == "soat o'n ikki o'ttiz da"
    # lang berilmasa raqamlar o'zgarmaydi
    assert c("300 000") == "300 000"
