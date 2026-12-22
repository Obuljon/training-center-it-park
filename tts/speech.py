"""Ota-onaga ovozli xabar uchun matnni tozalash: belgilar o'qilmaydi, faqat so'zlar va raqamlar."""

import re

from numwords import number_words

_TIME = re.compile(r"\b([01]?\d|2[0-3])[:.]([0-5]\d)\b")
_EDGE_QUOTE = re.compile(r"(?<!\w)['‘’ʻʼ`´]+|['‘’ʻʼ`´]+(?!\w)")  # so'z ichidagi apostrof (o'qituvchi) qoladi
_DROP = re.compile(r"[«»\"“”„()\[\]{}<>]")
_TO_SPACE = re.compile(r"[:;/\\|_\-–—−=+*#@~^%&•·…]")
_SPACES = re.compile(r"\s+")
_GROUPED = re.compile(r"(?<![\d.,])\d{1,3}(?: \d{3})+(?![\d])")  # 300 000 → 300000
_DIGITS = re.compile(r"\d+(?:[.,]\d+)?")


def clean_for_speech(text: str, lang: str | None = None) -> str:
    """12:30 → "12 30"; 998-90-123-45-67 → "998 90 123 45 67"; qavs, tirnoq, chiziqcha va shu kabilar tashlanadi.
    Gap oxiridagi nuqta/vergul/so'roq/undov faqat pauza beradi (ular aytilmaydi), shuning uchun saqlanadi."""
    t = _TIME.sub(r"\1 \2", text)
    t = _DROP.sub(" ", t)
    t = _EDGE_QUOTE.sub("", t)
    t = _TO_SPACE.sub(" ", t)
    t = re.sub(r"\s+([.,!?])", r"\1", t)
    t = re.sub(r"([.,!?])\1+", r"\1", t)
    t = _SPACES.sub(" ", t).strip()
    if lang:
        # Raqamlar so'z bilan o'qiladi: "300 000" → "uch yuz ming" (TTS bo'linib o'qib yubormasin)
        t = _GROUPED.sub(lambda m: m.group().replace(" ", ""), t)
        t = _DIGITS.sub(lambda m: number_words(m.group(), lang), t)
        t = _SPACES.sub(" ", t).strip()
    return t
