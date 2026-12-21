import asyncio
import wave

import audio_io as aio
from render import Clip, GAP_SENTENCE_MS, render
from textplan import Other, plan


class FakeSynth:
    """Har so'z uchun 300 ms ovoz, har bo'lak 100 ms bosh va 100 ms oxir jimlik (kesilgan holda qaytadi)"""

    hits = misses = 0

    def __init__(self, drop_events_for: str | None = None):
        self.calls: list[tuple[str, str]] = []
        self.drop = drop_events_for

    async def clip(self, lang, text):
        self.calls.append((lang, text))
        n = len(text.split())
        pcm = b"\x10\x10" * (aio.RATE * 300 * n // 1000)
        ev = [(300.0 * i, 280.0) for i in range(n)]
        if self.drop and self.drop in text:
            ev = ev[:-1]
        return Clip(pcm, ev)


def run(coro):
    return asyncio.run(coro)


def test_timeline_is_monotonic_and_matches_audio_length(tmp_path):
    doc = plan("JavaScript dasturlash tilida 2 ta modul bor. Ikkinchi gap.", [Other("JavaScript", "en")])
    synth = FakeSynth()
    res = run(render("a" * 64, doc, synth, tmp_path))
    words = [w for s in res["sentences"] for w in s["words"]]
    assert [w["w"] for w in words][:3] == ["JavaScript", "dasturlash", "tilida"]
    starts = [w["s"] for w in words]
    assert starts == sorted(starts)
    assert all(w["e"] >= w["s"] for w in words)
    # JavaScript — ingliz bo'lak (1 so'z), keyingilari uzbek bo'lak
    assert synth.calls[0] == ("en", "JavaScript")
    assert synth.calls[1][0] == "uz"
    # til almashganda pauza yo'q: 2-so'z aynan 1-so'z tugagan joyda boshlanadi (300 ms)
    assert words[1]["s"] == 300
    mp3 = tmp_path / ("a" * 64 + ".mp3")
    assert mp3.exists() and mp3.stat().st_size > 0
    assert abs(res["duration_ms"] - res["sentences"][-1]["e"]) <= 1


def test_sentence_gap_and_number_notes(tmp_path):
    doc = plan("Bir 2 uch. To'rt besh.", [])
    res = run(render("b" * 64, doc, FakeSynth(), tmp_path))
    s0, s1 = res["sentences"]
    assert s1["s"] - s0["e"] == GAP_SENTENCE_MS
    assert res["notes"][0]["w"] == "2" and res["notes"][0]["say"] == "ikki"
    # raqam bitta ko'rinadigan so'z, lekin o'qilishi bir nechta so'z bo'lishi mumkin
    doc = plan("Yil 2024 edi.", [])
    res = run(render("c" * 64, doc, FakeSynth(), tmp_path))
    w = {x["w"]: x for x in res["sentences"][0]["words"]}
    assert w["2024"]["e"] - w["2024"]["s"] >= 800  # "ikki ming yigirma to'rt" = 4 so'z


def test_event_count_mismatch_falls_back_to_proportional(tmp_path):
    doc = plan("Salom dunyo bu juda yaxshi.", [])
    res = run(render("d" * 64, doc, FakeSynth(drop_events_for="Salom"), tmp_path))
    assert res["stats"]["estimated_spans"] == 1
    words = res["sentences"][0]["words"]
    assert words[0]["s"] == 0 and words[-1]["e"] >= words[-2]["e"]


def test_code_block_is_in_output_but_not_timed(tmp_path):
    doc = plan("Misol:\n\n```\nx = 1\n```\n\nTugadi.", [])
    res = run(render("e" * 64, doc, FakeSynth(), tmp_path))
    assert [("code" in s) for s in res["sentences"]] == [False, True, False]


def test_trim_silence_keeps_speech_and_reports_lead():
    quiet = b"\x00\x00" * (aio.RATE // 2)  # 500 ms jim
    loud = b"\x40\x1f" * (aio.RATE // 5)  # 200 ms ovoz
    trimmed, lead = aio.trim_silence(quiet + loud + quiet)
    assert 480 <= lead <= 500
    assert 200 <= len(trimmed) / 2 / aio.MS_PER_S * 1000 <= 240 if hasattr(aio, "MS_PER_S") else 200 <= len(trimmed) / 2 / (aio.RATE / 1000) <= 240
    assert aio.trim_silence(quiet)[1] == 0  # butunlay jim — tegilmaydi
