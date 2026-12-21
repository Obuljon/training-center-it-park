"""Ovoz servisi: matn + (AI bergan) atamalar ro'yxati -> bitta mp3 va so'z vaqtlari.

Faqat ichki foydalanish uchun (127.0.0.1): `TTS_TOKEN` berilsa, `X-TTS-Token` sarlavhasi shunga teng bo'lishi shart.
"""

from __future__ import annotations

import asyncio
import hmac
import os
from pathlib import Path
from typing import Literal

from fastapi import Depends, FastAPI, Header, HTTPException
from pydantic import BaseModel, Field

from render import EdgeSynth, render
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


def _auth(x_tts_token: str = Header(default="")) -> None:
    if TOKEN and not hmac.compare_digest(x_tts_token, TOKEN):
        raise HTTPException(401, "token noto'g'ri")


class OtherIn(BaseModel):
    text: str = Field(min_length=1, max_length=300)
    lang: Literal["uz", "en", "ru"]


class Voices(BaseModel):
    uz: str | None = Field(default=None, pattern=VOICE_RE)
    en: str | None = Field(default=None, pattern=VOICE_RE)
    ru: str | None = Field(default=None, pattern=VOICE_RE)


class SynthIn(BaseModel):
    job: str = Field(pattern=r"^[a-f0-9]{64}$")
    text: str = Field(min_length=1)
    main: Literal["uz", "en", "ru"] = "uz"
    others: list[OtherIn] = Field(default_factory=list, max_length=3000)
    voices: Voices = Field(default_factory=Voices)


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
