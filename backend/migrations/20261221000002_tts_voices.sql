-- Dars audiosi ovozlari: har bir admin (tenant) o'z biznesi uchun har til uchun ovozni tanlaydi.
-- Qator yo'q bo'lsa — standart ovoz (`domain::voices::DEFAULTS`). tenant_id NULL — owner'ning o'zi.
CREATE TABLE tts_voices (
    tenant_id  UUID REFERENCES persons(id) ON DELETE CASCADE,
    lang       TEXT NOT NULL CHECK (lang IN ('uz', 'en', 'ru')),
    voice      TEXT NOT NULL CHECK (voice ~ '^[a-z]{2,3}-[A-Z]{2}-[A-Za-z]+Neural$'),
    updated_by UUID REFERENCES persons(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX tts_voices_uniq
    ON tts_voices (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), lang);
