#!/usr/bin/env python3
"""Lokal TTS (internetsiz, bepul) — notifier uchun TTS_PROVIDER=command. Tillar: uz, ru, en.

Matnni stdin'dan oladi, WAV faylni argv[1] ga yozadi, argv[2] — til (default uz):
    echo "Assalomu alaykum" | python3 scripts/mms_tts.py /tmp/out.wav uz
    echo "Здравствуйте" | python3 scripts/mms_tts.py /tmp/out.wav ru

.env:
    TTS_PROVIDER=command
    TTS_COMMAND=python3 scripts/mms_tts.py {out} {lang}

O'rnatish (bir marta):
    pip install torch transformers scipy --break-system-packages
Modellar birinchi ishga tushganda Hugging Face'dan yuklanadi (har biri ~145 MB):
    uz: facebook/mms-tts-uzb-script_cyrillic, ru: facebook/mms-tts-rus, en: facebook/mms-tts-eng

DIQQAT: MMS modellari CC-BY-NC-4.0 litsenziyasida (notijorat foydalanish). Pullik o'quv markazi
production'i uchun Azure Speech (TTS_PROVIDER=azure, uz-UZ-MadinaNeural) tavsiya etiladi.
O'zbek modeli faqat kirill yozuvini tushunadi, shuning uchun lotin matn avval kirillga o'giriladi.
"""

import re
import sys

# Ikki harfli birikmalar avval (tartib muhim)
DIGRAPHS = [
    ("o'", "ў"), ("o‘", "ў"), ("oʻ", "ў"), ("o’", "ў"),
    ("g'", "ғ"), ("g‘", "ғ"), ("gʻ", "ғ"), ("g’", "ғ"),
    ("sh", "ш"), ("ch", "ч"), ("yo", "ё"), ("yu", "ю"), ("ya", "я"), ("ye", "е"),
]
SINGLE = {
    "a": "а", "b": "б", "d": "д", "e": "е", "f": "ф", "g": "г", "h": "ҳ", "i": "и", "j": "ж",
    "k": "к", "l": "л", "m": "м", "n": "н", "o": "о", "p": "п", "q": "қ", "r": "р", "s": "с",
    "t": "т", "u": "у", "v": "в", "x": "х", "y": "й", "z": "з", "c": "с", "w": "в",
    "'": "ъ", "’": "ъ", "ʼ": "ъ",
}


def latin_to_cyrillic(text: str) -> str:
    out = []
    for word in re.split(r"(\s+)", text):
        w = word.lower()
        # So'z boshidagi "e" → "э" (masalan: ertaga → эртага)
        if w.startswith("e"):
            w = "э" + w[1:]
        for lat, cyr in DIGRAPHS:
            w = w.replace(lat, cyr)
        out.append("".join(SINGLE.get(ch, ch) for ch in w))
    return "".join(out)


MODELS = {
    "uz": "facebook/mms-tts-uzb-script_cyrillic",
    "ru": "facebook/mms-tts-rus",
    "en": "facebook/mms-tts-eng",
}


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("Foydalanish: echo 'matn' | mms_tts.py OUT.wav [uz|ru|en]")
    lang = sys.argv[2] if len(sys.argv) > 2 and sys.argv[2] in MODELS else "uz"
    text = sys.stdin.read().strip()
    if lang == "uz":
        text = latin_to_cyrillic(text)
    # Belgilarni model yaxshi o'qimaydi — oddiy tozalash
    text = text.replace("«", "").replace("»", "").replace(":", " ")

    import scipy.io.wavfile
    import torch
    from transformers import AutoTokenizer, VitsModel

    name = MODELS[lang]
    model = VitsModel.from_pretrained(name)
    tok = AutoTokenizer.from_pretrained(name)
    with torch.no_grad():
        wave = model(**tok(text, return_tensors="pt")).waveform
    scipy.io.wavfile.write(sys.argv[1], rate=model.config.sampling_rate, data=wave.squeeze().numpy())


if __name__ == "__main__":
    main()
