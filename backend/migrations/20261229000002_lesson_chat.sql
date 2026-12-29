-- Dars matni ostidagi AI yordamchi bilan yozishmalar (har dars uchun tarix)
CREATE TABLE lesson_chat_messages (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    group_id UUID NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    position INT NOT NULL,
    user_id UUID REFERENCES persons (id) ON DELETE SET NULL,
    role TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    content TEXT NOT NULL,
    -- yordamchi dars matnini o'zgartirganmi
    changed BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX lesson_chat_lesson_idx ON lesson_chat_messages (group_id, position, id);
