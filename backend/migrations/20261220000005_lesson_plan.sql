-- Dars rejasi: guruh uchun ketma-ket darslar (nomi + kontekst matni). O'qituvchi qo'lda yozadi yoki PDF/Word/matn
-- fayldan matn ajratib oladi. Fayl o'zi saqlanmaydi — faqat ajratilgan matn va fayl nomi.
CREATE TABLE lesson_plan_items (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    group_id    UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    position    INT NOT NULL CHECK (position > 0),   -- guruhdagi lesson_no bilan mos: 1-dars, 2-dars...
    title       TEXT NOT NULL,
    content     TEXT NOT NULL DEFAULT '',
    source      TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual', 'pdf', 'docx', 'txt')),
    file_name   TEXT,
    updated_by  UUID REFERENCES persons(id) ON DELETE SET NULL,
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (group_id, position)
);
