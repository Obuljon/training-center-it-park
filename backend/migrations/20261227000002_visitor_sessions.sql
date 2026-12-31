-- Landing tashrifchilari: qurilma (cookie, uzoq muddatli) va sessiyalar (15 daqiqa faolsizlikdan keyin yangisi).
-- IP va User-Agent saqlanmaydi.
CREATE TABLE visitors (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    first_seen  TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen   TIMESTAMPTZ NOT NULL DEFAULT now(),
    visits      INT NOT NULL DEFAULT 0 CHECK (visits >= 0)   -- sessiyalar soni
);
CREATE INDEX visitors_last_seen_idx ON visitors (last_seen);

CREATE TABLE visitor_sessions (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    visitor_id    UUID NOT NULL REFERENCES visitors(id) ON DELETE CASCADE,
    started_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    page_views    INT NOT NULL DEFAULT 0 CHECK (page_views >= 0),
    lang          TEXT NOT NULL DEFAULT 'uz' CHECK (lang IN ('uz','ru','en')),
    landing_path  TEXT NOT NULL DEFAULT '/',
    device        TEXT NOT NULL CHECK (device IN ('mobile','tablet','desktop')),
    referrer_host TEXT
);
CREATE INDEX visitor_sessions_visitor_idx ON visitor_sessions (visitor_id, started_at DESC);
CREATE INDEX visitor_sessions_last_idx ON visitor_sessions (last_at);

ALTER TABLE chat_sessions ADD COLUMN visitor_id UUID REFERENCES visitors(id) ON DELETE SET NULL;
CREATE INDEX chat_sessions_visitor_idx ON chat_sessions (visitor_id);
