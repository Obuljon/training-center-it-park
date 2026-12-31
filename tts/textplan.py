"""Matnni o'qishga tayyorlash: gaplarga bo'lish, har so'zning tilini aniqlash, raqamlarni so'zga aylantirish.

Sof mantiq (tarmoq va fayl yo'q) — shuning uchun to'liq testlanadi. AI faqat `others` ro'yxatini beradi
(asosiy tildan farq qiladigan atama/iboralar); matnning o'zi hech qachon o'zgarmaydi.
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from numwords import PERCENT, number_words, uz_ordinal

LANGS = ("uz", "en", "ru", "tr", "ko")
YEAR_SUFFIXES = {"yil", "yilda", "yilgi", "yildan", "yilning"}
APOS = "'ʻ’`"
_CYR = re.compile(r"[а-яёА-ЯЁўқғҳЎҚҒҲ]")
_HANGUL = re.compile(r"[\u1100-\u11ff\u3130-\u318f\uac00-\ud7a3]")
_DIGIT = re.compile(r"\d")
_WORD = re.compile(r"\w")


@dataclass
class Part:
    lang: str
    say: str  # ovozga beriladigan matn


@dataclass
class Token:
    text: str  # ekranda ko'rinadigan so'z
    parts: list[Part] = field(default_factory=list)  # bo'sh = o'qilmaydi (belgi, tire)
    num: bool = False
    why: str = ""


@dataclass
class Sentence:
    tokens: list[Token]
    base: str
    para: int


@dataclass
class CodeBlock:
    text: str
    para: int


# Til belgisi: {en:Good morning}. Har so'z boshiga til, oxiriga tugash belgisi qo'yiladi —
# shunda gaplarga bo'lish belgini uzib yubormaydi.
_MARK = re.compile(r"\{(uz|en|ru|tr|ko):([^{}]*)\}")
_OPEN = {"uz": "\ue001", "en": "\ue002", "ru": "\ue003", "tr": "\ue004", "ko": "\ue005"}
_LANG_OF = {v: k for k, v in _OPEN.items()}
_CLOSE = "\ue000"
_MARKED = re.compile("([\ue001-\ue005])(.*?)\ue000")


def encode_marks(text: str) -> str:
    return _MARK.sub(lambda m: re.sub(r"\S+", lambda w: _OPEN[m.group(1)] + w.group() + _CLOSE, m.group(2)), text)


def marked_token(tok: str) -> Token:
    """Belgilangan so'z; belgidan keyingi qo'shimcha (Node.js'da) o'zbekcha o'qiladi"""
    m = _MARKED.search(tok)
    lang, inner = _LANG_OF[m.group(1)], m.group(2)
    pre, post = tok[: m.start()], tok[m.end() :]
    clean = pre + inner + post
    say = _speak_inline(pre + inner, lang) if _DIGIT.search(inner) else pre + inner
    suffix = post.lstrip(APOS)
    if _WORD.search(suffix):
        return Token(clean, [Part(lang, say), Part("uz", suffix)], why="belgilangan")
    return Token(clean, [Part(lang, say + post)], why="belgilangan")


def normalize(text: str) -> str:
    text = text.replace("\r\n", "\n").replace("\r", "\n").replace(" ", " ").replace("\t", " ")
    text = re.sub(r"[​‌‍﻿­]", "", text)
    return re.sub(r"[ ]{2,}", " ", text).strip()


def bare(w: str) -> str:
    return re.sub(r"[^\w]", "", w).lower()


def _stem(tok: str) -> str | None:
    """`Node.js'da` -> `Node.js` (apostrofdan oldingi qism); apostrof bo'lmasa None"""
    for i, ch in enumerate(tok):
        if ch in APOS and i > 0:
            return tok[:i]
    return None


# ---------------------------------------------------------------- bo'laklarga ajratish

def split_blocks(text: str) -> list[tuple[str, str]]:
    """```kod``` bloklarini ajratadi: [("text", ...), ("code", ...)]"""
    out: list[tuple[str, str]] = []
    pos = 0
    for m in re.finditer(r"```[^\n]*\n(.*?)```", text, flags=re.S):
        if m.start() > pos:
            out.append(("text", text[pos : m.start()]))
        out.append(("code", m.group(1).rstrip()))
        pos = m.end()
    if pos < len(text):
        out.append(("text", text[pos:]))
    return out


_END = (".", "!", "?", ":", ";", "…", '"', "»", ")")


def _lines_to_units(par: str) -> list[str]:
    """Qisqa qatorlar (sarlavha, ro'yxat, lug'at) — alohida birlik; uzun va tugallanmagan qator
    (PDF'dagi qator uzilishi) keyingisi bilan birlashadi."""
    units: list[str] = []
    cur = ""
    for raw in par.split("\n"):
        line = raw.strip()
        if not line:
            continue
        cur = f"{cur} {line}".strip() if cur else line
        wrapped = len(line) >= 60 and not line.endswith(_END)
        if not wrapped:
            units.append(cur)
            cur = ""
    if cur:
        units.append(cur)
    return units


def split_sentences(par: str) -> list[str]:
    out: list[str] = []
    for unit in _lines_to_units(par):
        out += [s.strip() for s in re.split(r"(?<=[.!?…])\s+(?=[A-ZА-ЯЁŎÇĞİÖŞÜ\uac00-\ud7a3\d\"«(\ue001-\ue005])", unit) if s.strip()]
    return out


# ---------------------------------------------------------------- atamalarni belgilash

@dataclass(frozen=True)
class Other:
    text: str
    lang: str


class Matcher:
    """AI bergan atama/iboralarni token ketma-ketligi sifatida qidiradi (eng uzunidan boshlab)."""

    def __init__(self, others: list[Other]):
        seen: dict[tuple[str, ...], str] = {}
        for o in others:
            keys = tuple(k for k in (bare(t) for t in o.text.split()) if k)
            if keys and o.lang in LANGS and keys not in seen:
                seen[keys] = o.lang
        self.phrases = sorted(seen.items(), key=lambda kv: -len(kv[0]))

    def mark(self, toks: list[str]) -> list[tuple[str, bool] | None]:
        """Har token uchun (til, apostrof-qo'shimcha bor-yo'qligi) yoki None"""
        marks: list[tuple[str, bool] | None] = [None] * len(toks)
        keys = [(bare(t), bare(_stem(t) or "")) for t in toks]
        i = 0
        while i < len(toks):
            hit = None
            for ph, lang in self.phrases:
                n = len(ph)
                if i + n > len(toks):
                    continue
                ok, stem_used = True, False
                for k in range(n):
                    whole, stem = keys[i + k]
                    if whole == ph[k]:
                        continue
                    if k == n - 1 and stem and stem == ph[k]:  # JavaScript'da: faqat oxirgi token qo'shimcha olishi mumkin
                        stem_used = True
                        continue
                    ok = False
                    break
                if ok:
                    hit = (n, lang, stem_used)
                    break
            if hit:
                n, lang, stem_used = hit
                for k in range(n):
                    marks[i + k] = (lang, stem_used and k == n - 1)
                i += n
            else:
                i += 1
        return marks


# ---------------------------------------------------------------- raqamlar

# Turk va koreys ovozlari raqamni o'zi to'g'ri o'qiydi (koreyschada ikki xil sanoq tizimi bor)
NATIVE_DIGITS = ("tr", "ko")


def _speak_inline(tok: str, lang: str) -> str:
    """ES6, HTTP/2 kabi aralash token: raqam guruhlarini so'zga aylantiradi"""
    if lang in NATIVE_DIGITS:
        return tok
    out = re.sub(r"\d+(?:[.,]\d+)?", lambda m: " " + number_words(m.group(), lang) + " ", tok)
    return re.sub(r"\s+([.,:;!?])", r"\1", out).strip()


_NUM = re.compile(r"^(\d+(?:[.,]\d+)?)(%?)(?:-([A-Za-z'ʻ’]+))?([.,:;!?]*)$")


def speak_number(tok: str, lang: str) -> str:
    if lang in NATIVE_DIGITS:
        return tok
    m = _NUM.match(tok)
    if not m:
        return _speak_inline(tok, lang)
    num, pct, suf, punct = m.groups()
    if suf and lang == "uz" and suf.lower() not in YEAR_SUFFIXES and num.isdigit():
        words = f"{uz_ordinal(int(num))} {suf}"
    elif suf:
        words = f"{number_words(num, lang)} {suf}"
    else:
        words = number_words(num, lang)
    if pct:
        words += " " + PERCENT[lang]
    return words + punct


# ---------------------------------------------------------------- gap

def _script_lang(tok: str, latin: str) -> str:
    """Belgisiz so'z tili: yozuvidan (koreys, kirill) yoki lotin yozuvidagi asosiy til"""
    if _HANGUL.search(tok):
        return "ko"
    return "ru" if _CYR.search(tok) else latin


def build_sentence(text: str, matcher: Matcher, main: str, para: int) -> Sentence:
    latin = main if main in ("uz", "en", "tr") else "uz"
    toks = text.split()
    marks = matcher.mark(toks)
    tokens: list[Token] = []
    for t, mk in zip(toks, marks):
        if _MARKED.search(t):
            tokens.append(marked_token(t))
            continue
        t = re.sub("[\ue000-\ue005]", "", t)
        if not _WORD.search(t):
            tokens.append(Token(t))  # "—", "=", "..." : ekranda bor, ovozda yo'q
        elif _DIGIT.search(t):
            if mk:  # atamaning bir qismi (ES6, HTTP/2)
                tokens.append(Token(t, [Part(mk[0], _speak_inline(t, mk[0]))], num=True, why="atamaning bir qismi"))
            else:
                tokens.append(Token(t, num=True))  # tili keyin qo'shnilarga qarab hal qilinadi
        elif mk:
            lang, has_suffix = mk
            stem = _stem(t)
            if has_suffix and stem:
                rest = t[len(stem) + 1 :]
                tokens.append(Token(t, [Part(lang, stem), Part("uz", rest)] if rest else [Part(lang, stem)]))
            else:
                tokens.append(Token(t, [Part(lang, t)]))
        else:
            tokens.append(Token(t, [Part(_script_lang(t, latin), t)]))
    base = _base_lang(tokens, latin)
    _resolve_numbers(tokens, base)
    return Sentence(tokens, base, para)


def _base_lang(tokens: list[Token], default: str) -> str:
    c = dict.fromkeys(LANGS, 0)
    for tk in tokens:
        if not tk.num:
            for p in tk.parts:
                if _WORD.search(p.say):
                    c[p.lang] += 1
    if sum(c.values()) == 0:
        return default
    best = max(LANGS, key=lambda l: (c[l], l == default))
    return best


def _resolve_numbers(tokens: list[Token], base: str) -> None:
    for i, tk in enumerate(tokens):
        if not tk.num or tk.parts:
            continue
        prev = tokens[i - 1] if i else None
        pure_en = prev is not None and not prev.num and len(prev.parts) == 1 and prev.parts[0].lang == "en"
        if pure_en and re.fullmatch(r"\d+(?:[.,]\d+)?[.,]?", tk.text):
            lang, tk.why = "en", "ingliz atamadan keyin"
        else:
            lang, tk.why = base, "gap tili"
        tk.parts = [Part(lang, speak_number(tk.text, lang))]


# ---------------------------------------------------------------- hujjat

def plan(text: str, others: list[Other], main: str = "uz") -> list[Sentence | CodeBlock]:
    """Butun matn -> gaplar va kod bloklari ketma-ketligi (abzats raqami bilan)"""
    matcher = Matcher(others)
    out: list[Sentence | CodeBlock] = []
    para = 0
    for kind, body in split_blocks(normalize(text)):
        if kind == "text":
            body = encode_marks(body)
        if kind == "code":
            if body.strip():
                out.append(CodeBlock(body, para))
                para += 1
            continue
        for chunk in re.split(r"\n\s*\n", body):
            if not chunk.strip():
                continue
            for s in split_sentences(chunk):
                out.append(build_sentence(s, matcher, main, para))
            para += 1
    return out
