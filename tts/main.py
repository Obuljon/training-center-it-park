"""Ovoz servisi: matn + (AI bergan) atamalar ro'yxati -> bitta mp3 va so'z vaqtlari.

Faqat ichki foydalanish uchun (127.0.0.1): `TTS_TOKEN` berilsa, `X-TTS-Token` sarlavhasi shunga teng bo'lishi shart.
"""

from __future__ import annotations

import asyncio
import hashlib
import hmac
import os
from pathlib import Path
from typing import Literal

from fastapi import Depends, FastAPI, Header, HTTPException, Response
from pydantic import BaseModel, Field

from render import EdgeSynth, render
from speech import clean_for_speech
from textplan import Other, plan

ROOT = Path(__file__).resolve().parent
AUDIO_DIR = Path(os.environ.get("TTS_AUDIO_DIR", ROOT.parent / "backend" / "data" / "audio")).resolve()
CACHE_DIR = Path(os.environ.get("TTS_CACHE_DIR", ROOT / ".cache")).resolve()
TOKEN = os.environ.get("TTS_TOKEN", "")
MAX_CHARS = int(os.environ.get("TTS_MAX_CHARS", "30000"))
CACHE_MAX_MB = int(os.environ.get("TTS_CACHE_MAX_MB", "500"))
VOICE_RE = r"^[a-z]{2,3}-[A-Z]{2}-[A-Za-z]+Neural$"

app = FastAPI(title="IT Park ovoz servisi", docs_url=None, redoc_url=None)
_one_job = asyncio.Semaphore(1)  # edge-tts'ni bosmaslik uchun bitta vazifa
_samples = asyncio.Semaphore(2)  # ovozni tinglab ko'rish uzoq vazifalarni kutib qolmasin

SAMPLE_TEXT = {
    "uz": "Assalomu alaykum! Bugungi darsimizga xush kelibsiz. Keling, birga o'rganamiz.",
    "en": "Hello! Welcome to today's lesson. Let's learn something new together.",
    "ru": "Здравствуйте! Добро пожаловать на сегодняшний урок. Давайте учиться вместе.",
    "tr": "Merhaba! Bugünkü dersimize hoş geldiniz. Haydi birlikte öğrenelim.",
    "ko": "안녕하세요! 오늘 수업에 오신 것을 환영합니다. 함께 배워 봅시다.",
}

Lang = Literal["uz", "en", "ru", "tr", "ko"]


def _auth(x_tts_token: str = Header(default="")) -> None:
    if TOKEN and not hmac.compare_digest(x_tts_token, TOKEN):
        raise HTTPException(401, "token noto'g'ri")


class OtherIn(BaseModel):
    text: str = Field(min_length=1, max_length=300)
    lang: Lang


class Voices(BaseModel):
    uz: str | None = Field(default=None, pattern=VOICE_RE)
    en: str | None = Field(default=None, pattern=VOICE_RE)
    ru: str | None = Field(default=None, pattern=VOICE_RE)
    tr: str | None = Field(default=None, pattern=VOICE_RE)
    ko: str | None = Field(default=None, pattern=VOICE_RE)


class SynthIn(BaseModel):
    job: str = Field(pattern=r"^[a-f0-9]{64}$")
    text: str = Field(min_length=1)
    main: Lang = "uz"
    others: list[OtherIn] = Field(default_factory=list, max_length=3000)
    voices: Voices = Field(default_factory=Voices)


class SampleIn(BaseModel):
    lang: Lang
    voice: str = Field(pattern=VOICE_RE)


class SayIn(BaseModel):
    lang: Literal["uz", "en", "ru"]
    text: str = Field(min_length=1, max_length=1500)
    voice: str | None = Field(default=None, pattern=VOICE_RE)


# Ota-onaga yuboriladigan qisqa ovozli xabar uchun standart ovozlar (notifier TTS_PROVIDER=service)
SAY_VOICES = {"uz": "uz-UZ-MadinaNeural", "ru": "ru-RU-SvetlanaNeural", "en": "en-US-JennyNeural"}


async def _sample_mp3(voice: str, text: str) -> bytes:
    import edge_tts

    last: Exception | None = None
    for attempt in range(3):
        try:
            chunks: list[bytes] = []

            async def pump() -> None:
                async for ch in edge_tts.Communicate(text, voice).stream():
                    if ch["type"] == "audio":
                        chunks.append(ch["data"])

            await asyncio.wait_for(pump(), timeout=30)
            if chunks:
                return b"".join(chunks)
        except Exception as e:  # tarmoq, vaqt, edge-tts o'zgarishi
            last = e
        await asyncio.sleep(1.0 * (attempt + 1))
    raise RuntimeError(f"Ovoz yaratib bo'lmadi ({voice}): {type(last).__name__ if last else 'bo`sh'}")


def _trim_cache() -> None:
    """Kesh limitdan oshsa — eng eskilarini o'chiradi"""
    files = [p for p in CACHE_DIR.rglob("*") if p.is_file()]
    total = sum(p.stat().st_size for p in files)
    if total <= CACHE_MAX_MB * 1024 * 1024:
        return
    for p in sorted(files, key=lambda p: p.stat().st_mtime):
        total -= p.stat().st_size
        p.unlink(missing_ok=True)
        if total <= CACHE_MAX_MB * 1024 * 1024 * 0.8:
            break


@app.get("/health")
async def health() -> dict:
    return {"ok": True}


@app.post("/synthesize", dependencies=[Depends(_auth)])
async def synthesize(req: SynthIn) -> dict:
    if len(req.text) > MAX_CHARS:
        raise HTTPException(413, f"matn juda uzun (>{MAX_CHARS} belgi)")
    doc = plan(req.text, [Other(o.text, o.lang) for o in req.others], req.main)
    if not any(tk.parts for d in doc if hasattr(d, "tokens") for tk in d.tokens):
        raise HTTPException(422, "o'qiladigan matn topilmadi")
    voices = {k: v for k, v in req.voices.model_dump().items() if v}
    async with _one_job:
        _trim_cache()
        try:
            return await render(req.job, doc, EdgeSynth(CACHE_DIR, voices), AUDIO_DIR)
        except RuntimeError as e:
            raise HTTPException(502, str(e)) from e


@app.post("/say", dependencies=[Depends(_auth)])
async def say(req: SayIn) -> Response:
    """Berilgan matnni bitta ovozda o'qiydi (mp3): ota-onaga ovozli xabar. Matn saqlanmaydi."""
    voice = req.voice or SAY_VOICES[req.lang]
    text = clean_for_speech(req.text, req.lang)
    if not any(c.isalnum() for c in text):
        raise HTTPException(422, "o'qiladigan matn topilmadi")
    if not voice.startswith(req.lang + "-"):
        raise HTTPException(422, "ovoz tilga mos emas")
    async with _samples:
        try:
            data = await _sample_mp3(voice, text)
        except RuntimeError as e:
            raise HTTPException(502, str(e)) from e
    return Response(data, media_type="audio/mpeg")


@app.post("/sample", dependencies=[Depends(_auth)])
async def sample(req: SampleIn) -> Response:
    """Ovozni tinglab ko'rish uchun qisqa namuna (mp3). Bir xil ovoz uchun diskdan beriladi."""
    if not req.voice.startswith(req.lang + "-"):
        raise HTTPException(422, "ovoz tilga mos emas")
    key = hashlib.sha256(f"s1|{req.voice}|{SAMPLE_TEXT[req.lang]}".encode()).hexdigest()
    path = CACHE_DIR / "samples" / f"{key}.mp3"
    if path.is_file():
        return Response(path.read_bytes(), media_type="audio/mpeg")
    async with _samples:
        try:
            data = await _sample_mp3(req.voice, SAMPLE_TEXT[req.lang])
        except RuntimeError as e:
            raise HTTPException(502, str(e)) from e
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_bytes(data)
    os.replace(tmp, path)
    return Response(data, media_type="audio/mpeg")
