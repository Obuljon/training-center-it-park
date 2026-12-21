"""Raqamni so'zga aylantirish (uz / en / ru). O'zbekcha uchun kutubxona yo'q — o'zimiz yozganmiz."""

import re

from num2words import num2words

_U = ["", "bir", "ikki", "uch", "to'rt", "besh", "olti", "yetti", "sakkiz", "to'qqiz"]
_T = ["", "o'n", "yigirma", "o'ttiz", "qirq", "ellik", "oltmish", "yetmish", "sakson", "to'qson"]

POINT = {"uz": "nuqta", "en": "point", "ru": "точка"}
PERCENT = {"uz": "foiz", "en": "percent", "ru": "процентов"}
MAX_INT = 10**12 - 1  # undan kattasini raqam-raqam o'qiymiz


def uz_int(n: int) -> str:
    if n == 0:
        return "nol"
    parts: list[str] = []
    for size, name in ((10**9, "milliard"), (10**6, "million"), (1000, "ming")):
        if n >= size:
            parts.append(f"{uz_int(n // size)} {name}")
            n %= size
    if n >= 100:
        hundreds = n // 100
        parts.append((_U[hundreds] + " " if hundreds > 1 else "") + "yuz")
        n %= 100
    if n >= 10:
        parts.append(_T[n // 10])
        n %= 10
    if n:
        parts.append(_U[n])
    return " ".join(parts)


def uz_ordinal(n: int) -> str:
    """1 -> birinchi, 2 -> ikkinchi, 15 -> o'n beshinchi"""
    last = uz_int(n).split()[-1]
    return uz_int(n) + ("nchi" if re.search(r"[aeiou]$", last) else "inchi")


def int_words(n: int, lang: str) -> str:
    if n > MAX_INT:
        return " ".join(int_words(int(d), lang) for d in str(n))
    return uz_int(n) if lang == "uz" else num2words(n, lang=lang)


def number_words(s: str, lang: str) -> str:
    """'12' / '3.14' / '3,5' -> so'zlar. O'nli kasr: butun qism + nuqta + raqamlar bittadan."""
    s = s.replace(",", ".")
    if "." in s:
        a, b = s.split(".", 1)
        return f"{int_words(int(a), lang)} {POINT[lang]} " + " ".join(int_words(int(d), lang) for d in b)
    return int_words(int(s), lang)
