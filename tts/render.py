"""Rejalashtirilgan matndan audio va so'z vaqtlarini yig'ish.

Har bir gap tillar bo'yicha bo'laklarga bo'linadi; har bo'lak o'z ovozida o'qiladi (edge-tts), boshi/oxiridagi
jimlik kesiladi va hammasi bitta mp3'ga ulanadi. Vaqtlar namuna (sample) soni bo'yicha hisoblanadi — siljish yo'q.
"""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Protocol

import audio_io as aio
from textplan import CodeBlock, Sentence

DEFAULT_VOICES = {"uz": "uz-UZ-MadinaNeural", "en": "en-US-AriaNeural", "ru": "ru-RU-SvetlanaNeural",
                  "tr": "tr-TR-EmelNeural", "ko": "ko-KR-SunHiNeural"}
GAP_SENTENCE_MS = 450
GAP_PARAGRAPH_MS = 900
MS = aio.RATE / 1000


@dataclass
class Clip:
    pcm: bytes  # kesilgan, 24 kHz mono 16 bit
    events: list[tuple[float, float]]  # so'z chegaralari (boshlanish, davomiylik) ms, kesishga moslangan


class Synth(Protocol):
    async def clip(self, lang: str, text: str) -> Clip: ...


class EdgeSynth:
    """edge-tts + ffmpeg; natijalar diskda keshlanadi (bir xil matn va ovoz qayta yaratilmaydi)"""

    def __init__(self, cache_dir: Path, voices: dict[str, str] | None = None, parallel: int = 3):
        self.cache_dir = cache_dir
        self.voices = {**DEFAULT_VOICES, **(voices or {})}
        self.sem = asyncio.Semaphore(parallel)
        self.hits = 0
        self.misses = 0
        cache_dir.mkdir(parents=True, exist_ok=True)

    def _paths(self, voice: str, text: str) -> tuple[Path, Path]:
        key = hashlib.sha256(f"v1|{voice}|{text}".encode()).hexdigest()
        d = self.cache_dir / key[:2]
        return d / f"{key}.pcm", d / f"{key}.json"

    async def clip(self, lang: str, text: str) -> Clip:
        voice = self.voices[lang]
        pcm_path, meta_path = self._paths(voice, text)
        if pcm_path.exists() and meta_path.exists():
            self.hits += 1
            return Clip(pcm_path.read_bytes(), [tuple(e) for e in json.loads(meta_path.read_text())])
        async with self.sem:
            self.misses += 1
            clip = await self._fetch(voice, text)
        pcm_path.parent.mkdir(parents=True, exist_ok=True)
        tmp = pcm_path.with_suffix(".tmp")
        tmp.write_bytes(clip.pcm)
        os.replace(tmp, pcm_path)
        meta_path.write_text(json.dumps(clip.events))
        return clip

    async def _fetch(self, voice: str, text: str) -> Clip:
        import edge_tts

        last: Exception | None = None
        for attempt in range(3):
            try:
                with tempfile.TemporaryDirectory() as d:
                    mp3, wav = Path(d) / "c.mp3", Path(d) / "c.wav"
                    events: list[tuple[float, float]] = []
                    comm = edge_tts.Communicate(text, voice, boundary="WordBoundary")
                    with open(mp3, "wb") as f:
                        async def pump():
                            async for ch in comm.stream():
                                if ch["type"] == "audio":
                                    f.write(ch["data"])
                                elif ch["type"] == "WordBoundary":
                                    events.append((ch["offset"] / 10000, ch["duration"] / 10000))

                        await asyncio.wait_for(pump(), timeout=60)
                    pcm = await aio.mp3_to_pcm(mp3, wav)
                    trimmed, lead = aio.trim_silence(pcm)
                    return Clip(trimmed, [(max(0.0, s - lead), d) for s, d in events])
            except Exception as e:  # tarmoq, vaqt, edge-tts o'zgarishi
                last = e
                await asyncio.sleep(1.5 * (attempt + 1))
        raise RuntimeError(f"Ovoz yaratib bo'lmadi ({voice}): {type(last).__name__}") from last


@dataclass
class Span:
    lang: str
    text: str
    items: list[tuple[int, int, int]]  # (gap indeksi, token indeksi, so'z soni)


def spans_of(sent: Sentence) -> list[Span]:
    spans: list[Span] = []
    for ti, tk in enumerate(sent.tokens):
        for p in tk.parts:
            n = len(p.say.split())
            if spans and spans[-1].lang == p.lang:
                spans[-1].text += " " + p.say
                spans[-1].items.append((0, ti, n))
            else:
                spans.append(Span(p.lang, p.say, [(0, ti, n)]))
    return spans


async def render(job: str, doc: list[Sentence | CodeBlock], synth: Synth, out_dir: Path) -> dict:
    """Natija: {"duration_ms", "sentences": [...], "notes": [...], "stats": {...}}; mp3 `out_dir/<job>.mp3` ga yoziladi"""
    # 1) hamma bo'laklarni parallel yaratamiz (kesh + semafor)
    plans = [(it, spans_of(it)) if isinstance(it, Sentence) else (it, []) for it in doc]
    flat = [sp for _, sps in plans for sp in sps]
    clips = await asyncio.gather(*(synth.clip(sp.lang, sp.text) for sp in flat))
    it_clips = iter(clips)

    # 2) ketma-ket yig'amiz
    out_dir.mkdir(parents=True, exist_ok=True)
    tmp_wav = out_dir / f".{job}.wav"
    tmp_mp3 = out_dir / f".{job}.tmp.mp3"
    sentences: list[dict] = []
    notes: list[dict] = []
    mismatched = 0
    pos = 0  # namunalarda
    prev_para: int | None = None
    first = True
    w = aio.write_wav_header(tmp_wav)
    try:
        def put(pcm: bytes) -> None:
            nonlocal pos
            w.writeframes(pcm)
            pos += len(pcm) // 2

        for item, sps in plans:
            if isinstance(item, CodeBlock):
                sentences.append({"p": item.para, "code": item.text})
                continue
            if not sps:  # faqat belgilardan iborat gap
                sentences.append({"p": item.para, "s": round(pos / MS), "e": round(pos / MS), "words": [{"w": t.text, "s": round(pos / MS), "e": round(pos / MS), "lang": item.base} for t in item.tokens]})
                continue
            if not first:
                put(aio.silence_pcm(GAP_PARAGRAPH_MS if item.para != prev_para else GAP_SENTENCE_MS))
            first = False
            prev_para = item.para
            s_pos = pos
            times: dict[int, list[float | None]] = {}
            for sp in sps:
                clip = next(it_clips)
                dur_ms = len(clip.pcm) / 2 / MS
                total_words = sum(n for _, _, n in sp.items)
                if len(clip.events) == total_words:
                    k = 0
                    bounds = []
                    for _, _, n in sp.items:
                        a = clip.events[k][0]
                        b = clip.events[k + n - 1][0] + clip.events[k + n - 1][1]
                        bounds.append((min(a, dur_ms), min(b, dur_ms)))
                        k += n
                else:  # so'z soni mos kelmadi — harf soniga mutanosib taqsimlaymiz
                    mismatched += 1
                    chars = sum(max(1, n) for _, _, n in sp.items)
                    acc = 0
                    bounds = []
                    for _, _, n in sp.items:
                        bounds.append((dur_ms * acc / chars, dur_ms * (acc + max(1, n)) / chars))
                        acc += max(1, n)
                base_ms = pos / MS
                for (_, ti, _), (a, b) in zip(sp.items, bounds):
                    t = times.setdefault(ti, [None, None])
                    if t[0] is None:
                        t[0] = base_ms + a
                    t[1] = base_ms + b
                put(clip.pcm)
            words = []
            last_end = s_pos / MS
            for ti, tk in enumerate(item.tokens):
                s, e = times.get(ti, [None, None])
                if s is None:  # o'qilmaydigan belgi — oldingi so'z oxirida turadi
                    s = e = last_end
                last_end = e
                wd: dict = {"w": tk.text, "lang": tk.parts[0].lang if tk.parts else item.base, "s": round(s), "e": round(e)}
                if tk.num and tk.parts:
                    wd["num"] = True
                    wd["say"] = " ".join(p.say for p in tk.parts)
                    notes.append({"w": tk.text, "lang": tk.parts[0].lang, "say": wd["say"], "why": tk.why})
                words.append(wd)
            sentences.append({"p": item.para, "s": round(s_pos / MS), "e": round(pos / MS), "words": words})
    finally:
        w.close()
    try:
        await aio.wav_to_mp3(tmp_wav, tmp_mp3)
        os.replace(tmp_mp3, out_dir / f"{job}.mp3")
    finally:
        tmp_wav.unlink(missing_ok=True)
        tmp_mp3.unlink(missing_ok=True)
    return {
        "duration_ms": round(pos / MS),
        "sentences": sentences,
        "notes": notes[:300],
        "stats": {"spans": len(flat), "estimated_spans": mismatched, "cache_hits": getattr(synth, "hits", 0), "cache_misses": getattr(synth, "misses", 0)},
    }
