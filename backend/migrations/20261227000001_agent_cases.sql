-- Davomat nazoratchisi: ketma-ket dars qoldirgan o'quvchi uchun "case" (ish) — ota-onaga xabar menejer tasdig'i bilan ketadi
CREATE TABLE agent_cases (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id         UUID REFERENCES persons(id),
    kind              TEXT NOT NULL DEFAULT 'absence_streak',
    student_id        UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    group_id          UUID NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
    parent_contact_id UUID NOT NULL REFERENCES parent_contacts(id) ON DELETE CASCADE,
    -- pending_approval → awaiting_reply → reply_review → closed;  pending_approval → rejected
    status            TEXT NOT NULL DEFAULT 'pending_approval'
                      CHECK (status IN ('pending_approval','awaiting_reply','reply_review','closed','rejected')),
    absent_count      INT NOT NULL,
    language          TEXT NOT NULL DEFAULT 'uz' CHECK (language IN ('uz','ru','en')),
    draft_text        TEXT NOT NULL,                 -- ota-onaga ketadigan xabar (menejer tahrirlashi mumkin)
    ai_written        BOOLEAN NOT NULL DEFAULT FALSE, -- matnni LLM yozdimi (aks holda tayyor shablon)
    job_id            UUID REFERENCES notification_jobs(id) ON DELETE SET NULL,
    sent_at           TIMESTAMPTZ,
    parent_reply      TEXT,                           -- ota-onaning javobi
    replied_at        TIMESTAMPTZ,
    reason            TEXT,                           -- LLM: sabab (qisqa)
    reason_kind       TEXT CHECK (reason_kind IN ('illness','family','transport','work','lost_interest','other','unknown')),
    return_date       DATE,                           -- LLM: qaytish sanasi (ota-ona aytgan bo'lsa)
    severity          TEXT CHECK (severity IN ('low','medium','high')),
    suggested_reply   TEXT,                           -- LLM: ota-onaga javob matni (menejer tasdiqlaydi)
    closed_note       TEXT,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Bitta o'quvchi-guruh uchun bir vaqtda bitta ochiq case
CREATE UNIQUE INDEX agent_cases_open_uq ON agent_cases (student_id, group_id) WHERE status NOT IN ('closed','rejected');
CREATE INDEX agent_cases_tenant_status ON agent_cases (tenant_id, status, created_at DESC);
CREATE INDEX agent_cases_student ON agent_cases (student_id, created_at DESC);
