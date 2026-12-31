-- Dars matnining ovozli varianti: bir marta yaratiladi, hamma shu tayyor audiodan foydalanadi.
-- Audio matn mazmuniga (text_hash) bog'lanadi, dars raqamiga emas: reja qayta saqlansa yoki darslar
-- o'rni almashsa ham o'zgarmagan matnning audiosi saqlanib qoladi. Mp3 fayl `AUDIO_DIR/<text_hash>.mp3`.
CREATE TABLE lesson_audio (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id     UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    text_hash    TEXT NOT NULL CHECK (text_hash ~ '^[a-f0-9]{64}$'),
    chars        INT NOT NULL CHECK (chars > 0),
    status       TEXT NOT NULL CHECK (status IN ('queued', 'processing', 'ready', 'failed')),
    -- xato kodi (frontend tarjima qiladi): llm_key, llm_limit, llm_busy, llm_other, tts_down, tts_failed, internal
    error        TEXT,
    -- yaratilayotgan matn nusxasi: tayyor bo'lgach tozalanadi (reja o'zgarsa ham ish buzilmasin)
    input        TEXT,
    duration_ms  INT CHECK (duration_ms IS NULL OR duration_ms > 0),
    -- gaplar -> so'zlar -> boshlanish/tugash (ms); pleer belgilash uchun
    timeline     JSONB,
    -- boshqa guruhdagi tayyor audiodan nusxa olingan (AI va ovoz servisi ishlatilmagan)
    reused       BOOLEAN NOT NULL DEFAULT false,
    requested_by UUID REFERENCES persons(id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (group_id, text_hash),
    CHECK (status <> 'ready' OR (duration_ms IS NOT NULL AND timeline IS NOT NULL))
);
CREATE INDEX lesson_audio_active ON lesson_audio (status) WHERE status IN ('queued', 'processing');
CREATE INDEX lesson_audio_hash ON lesson_audio (text_hash) WHERE status = 'ready';
