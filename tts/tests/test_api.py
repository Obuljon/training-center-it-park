from fastapi.testclient import TestClient

import main

client = TestClient(main.app)
JOB = "f" * 64


def body(**kw):
    return {"job": JOB, "text": "Salom dunyo.", **kw}


def test_health():
    assert client.get("/health").json() == {"ok": True}


def test_rejects_bad_job_and_bad_voice_and_too_long(monkeypatch):
    assert client.post("/synthesize", json=body(job="../x")).status_code == 422
    assert client.post("/synthesize", json=body(voices={"uz": "../../etc"})).status_code == 422
    monkeypatch.setattr(main, "MAX_CHARS", 10)
    assert client.post("/synthesize", json=body(text="x" * 11)).status_code == 413


def test_token_is_required_when_configured(monkeypatch):
    monkeypatch.setattr(main, "TOKEN", "sir")
    assert client.post("/synthesize", json=body()).status_code == 401
    assert client.post("/synthesize", json=body(), headers={"X-TTS-Token": "xato"}).status_code == 401


def test_nothing_to_read(monkeypatch):
    assert client.post("/synthesize", json=body(text="—  ...  ===")).status_code == 422


def test_sample_returns_cached_mp3_and_checks_language(monkeypatch):
    calls = []

    async def fake(voice, text):
        calls.append(voice)
        return b"ID3-mp3"

    monkeypatch.setattr(main, "_sample_mp3", fake)
    ok = client.post("/sample", json={"lang": "en", "voice": "en-US-EmmaNeural"})
    assert ok.status_code == 200 and ok.headers["content-type"] == "audio/mpeg" and ok.content == b"ID3-mp3"
    again = client.post("/sample", json={"lang": "en", "voice": "en-US-EmmaNeural"})
    assert again.content == b"ID3-mp3" and calls == ["en-US-EmmaNeural"], "ikkinchi marta keshdan"
    assert client.post("/sample", json={"lang": "uz", "voice": "en-US-EmmaNeural"}).status_code == 422
    assert client.post("/sample", json={"lang": "en", "voice": "../x"}).status_code == 422


def test_sample_needs_token_when_configured(monkeypatch):
    monkeypatch.setattr(main, "TOKEN", "sir")
    assert client.post("/sample", json={"lang": "en", "voice": "en-US-EmmaNeural"}).status_code == 401


def test_say_reads_text_with_default_voice_and_checks_input(monkeypatch):
    calls = []

    async def fake(voice, text):
        calls.append((voice, text))
        return b"ID3-say"

    monkeypatch.setattr(main, "_sample_mp3", fake)
    ok = client.post("/say", json={"lang": "uz", "text": "Farzandingiz darsga kelmadi"})
    assert ok.status_code == 200 and ok.headers["content-type"] == "audio/mpeg" and ok.content == b"ID3-say"
    assert calls == [("uz-UZ-MadinaNeural", "Farzandingiz darsga kelmadi")]
    assert client.post("/say", json={"lang": "uz", "text": "x", "voice": "en-US-JennyNeural"}).status_code == 422
    assert client.post("/say", json={"lang": "uz", "text": ""}).status_code == 422
    assert client.post("/say", json={"lang": "xx", "text": "x"}).status_code == 422


def test_say_needs_token_when_configured(monkeypatch):
    monkeypatch.setattr(main, "TOKEN", "sir")
    assert client.post("/say", json={"lang": "uz", "text": "x"}).status_code == 401


def test_say_cleans_symbols_before_reading(monkeypatch):
    seen = []

    async def fake(voice, text):
        seen.append(text)
        return b"ID3"

    monkeypatch.setattr(main, "_sample_mp3", fake)
    assert client.post("/say", json={"lang": "uz", "text": "«Frontend» soat 12:30 da"}).status_code == 200
    assert seen == ["Frontend soat o'n ikki o'ttiz da"]
    assert client.post("/say", json={"lang": "uz", "text": "— ::: ()"}).status_code == 422
