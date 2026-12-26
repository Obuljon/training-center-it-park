-- Admin AI agentlari: har agentning o'z nomi, ko'rsatmasi, API kaliti va ruxsat etilgan vositalari bor.
-- Suhbatlar agentga bog'lanadi; agent kutayotgan savol/tasdiq va tugatgan ishlari qo'ng'iroqchada (bildirishnoma) ko'rinadi.
CREATE TABLE agents (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    person_id    UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    name         TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 40),
    instructions TEXT NOT NULL DEFAULT '' CHECK (char_length(instructions) <= 2000),
    -- NULL — "Chatbot uchun" belgilangan kalit
    api_key_id   UUID REFERENCES api_keys(id) ON DELETE SET NULL,
    tools        TEXT[] NOT NULL DEFAULT '{}',
    position     INT NOT NULL DEFAULT 0,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX agents_person_name ON agents (person_id, lower(name));

-- Agent kiritilishidan oldingi (kunlar emas, soatlar yoshidagi) sinov suhbatlari agentsiz qolardi — o'chiriladi
ALTER TABLE agent_conversations ADD COLUMN agent_id UUID REFERENCES agents(id) ON DELETE CASCADE;
DELETE FROM agent_conversations WHERE agent_id IS NULL;
ALTER TABLE agent_conversations ALTER COLUMN agent_id SET NOT NULL;
CREATE INDEX agent_conversations_agent ON agent_conversations (agent_id, updated_at DESC);

CREATE TABLE agent_notifications (
    id              BIGSERIAL PRIMARY KEY,
    person_id       UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    agent_id        UUID NOT NULL REFERENCES agents(id) ON DELETE CASCADE,
    conversation_id UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE,
    -- ask: savol kutmoqda, confirm: tasdiq kutmoqda, done: ish tugadi, failed: xato (text — xato kodi)
    kind            TEXT NOT NULL CHECK (kind IN ('ask', 'confirm', 'done', 'failed')),
    text            TEXT NOT NULL DEFAULT '',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    read_at         TIMESTAMPTZ
);
CREATE INDEX agent_notifications_person ON agent_notifications (person_id, id DESC);
CREATE INDEX agent_notifications_unread ON agent_notifications (person_id) WHERE read_at IS NULL;
