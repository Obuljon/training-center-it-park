"""Past darajadagi audio yordamchilari: jimlikni kesish, WAV yig'ish, mp3 kodlash (ffmpeg)."""

import array
import asyncio
import math
import wave
from pathlib import Path

RATE = 24000  # Hz, mono, 16 bit
WIN = RATE // 100  # 10 ms


def _rms(samples: array.array) -> float:
    return math.sqrt(sum(x * x for x in samples) / max(1, len(samples)))


def trim_silence(pcm: bytes, pad_ms: int = 12, threshold: float = 350.0) -> tuple[bytes, int]:
    """Boshi va oxiridagi jimlikni kesadi. (kesilgan pcm, boshidan kesilgan millisekund)"""
    s = array.array("h")
    s.frombytes(pcm[: len(pcm) // 2 * 2])
    n = len(s)
    first, last = 0, n
    for i in range(0, n - WIN, WIN):
        if _rms(s[i : i + WIN]) > threshold:
            first = i
            break
    else:
        return pcm, 0  # butunlay jim — tegmaymiz
    for i in range(n - WIN, 0, -WIN):
        if _rms(s[i : i + WIN]) > threshold:
            last = min(n, i + WIN)
            break
    pad = RATE * pad_ms // 1000
    first = max(0, first - pad)
    last = min(n, last + pad)
    return s[first:last].tobytes(), round(first * 1000 / RATE)


async def run(*cmd: str) -> None:
    p = await asyncio.create_subprocess_exec(*cmd, stdout=asyncio.subprocess.DEVNULL, stderr=asyncio.subprocess.PIPE)
    _, err = await p.communicate()
    if p.returncode != 0:
        raise RuntimeError(f"{cmd[0]} xato: {err.decode(errors='replace')[-300:]}")


async def mp3_to_pcm(mp3: Path, wav: Path) -> bytes:
    await run("ffmpeg", "-y", "-loglevel", "error", "-i", str(mp3), "-ar", str(RATE), "-ac", "1", str(wav))
    with wave.open(str(wav)) as w:
        return w.readframes(w.getnframes())


async def wav_to_mp3(wav: Path, mp3: Path, bitrate: str = "64k") -> None:
    await run("ffmpeg", "-y", "-loglevel", "error", "-i", str(wav), "-c:a", "libmp3lame", "-b:a", bitrate, str(mp3))


def write_wav_header(path: Path):
    w = wave.open(str(path), "wb")
    w.setnchannels(1)
    w.setsampwidth(2)
    w.setframerate(RATE)
    return w


def silence_pcm(ms: int) -> bytes:
    return b"\x00\x00" * (RATE * ms // 1000)
