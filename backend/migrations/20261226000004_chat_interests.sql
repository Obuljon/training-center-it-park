-- Landing chatbot (agent) suhbat davomida mehmonning qiziqishlarini o'zi aniqlab yozadi.
-- Faqat anonim sessiyaga bog'lanadi (IP, ism, telefon saqlanmaydi); ariza qoldirilsa chat_sessions.lead_id orqali bog'lanadi.
CREATE TABLE chat_interests (
    id          BIGSERIAL PRIMARY KEY,
    session_id  UUID NOT NULL REFERENCES chat_sessions(id) ON DELETE CASCADE,
    -- katalogdagi kurs (bo'lsa); kursi yo'q yo'nalishlar faqat `topic` bilan yoziladi
    course_id   UUID REFERENCES courses(id) ON DELETE SET NULL,
    topic       TEXT NOT NULL CHECK (char_length(topic) BETWEEN 1 AND 60),
    -- 1 — tilga olindi, 2 — aniq qiziqish, 3 — kuchli (narx, yozilish haqida so'radi)
    strength    SMALLINT NOT NULL DEFAULT 2 CHECK (strength BETWEEN 1 AND 3),
    level       TEXT CHECK (level IN ('beginner', 'intermediate', 'advanced')),
    goal        TEXT CHECK (goal IN ('job', 'university', 'hobby', 'career_change', 'other')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Bir sessiyada bir xil (kurs, mavzu) takrorlanmaydi: qayta tilga olinsa kuchi yangilanadi
CREATE UNIQUE INDEX chat_interests_uniq
    ON chat_interests (session_id, (COALESCE(course_id, '00000000-0000-0000-0000-000000000000'::uuid)), (lower(topic)));
CREATE INDEX chat_interests_created_idx ON chat_interests (created_at DESC);
CREATE INDEX chat_interests_course_idx ON chat_interests (course_id) WHERE course_id IS NOT NULL;
