-- Panelga kirgan qurilmalar (sessiyalar): ro'yxat, tarix va masofadan chiqarish.
CREATE TABLE auth_sessions (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    person_id      UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    device_id      UUID,            -- brauzer o'zi yaratgan barqaror id: qayta kirish shu qurilmaning o'rnini oladi
    os             TEXT NOT NULL,
    browser        TEXT NOT NULL,
    kind           TEXT NOT NULL CHECK (kind IN ('mobile','tablet','desktop')),
    ip             TEXT NOT NULL,
    token_version  INT NOT NULL,    -- persons.token_version o'zgarsa (parol tiklandi) sessiya o'z-o'zidan bekor
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at     TIMESTAMPTZ NOT NULL,
    ended_at       TIMESTAMPTZ,
    ended_reason   TEXT CHECK (ended_reason IN ('logout','revoked','replaced','password'))
);
CREATE INDEX auth_sessions_person_idx ON auth_sessions (person_id, created_at DESC);
