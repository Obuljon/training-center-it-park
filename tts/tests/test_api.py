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
