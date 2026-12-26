-- Adminni o'chirish 24 soatlik muhlat bilan: shu vaqt ichida owner to'xtata oladi, keyin butun tenant arxivlanadi.
ALTER TABLE persons ADD COLUMN deletion_at TIMESTAMPTZ;
ALTER TABLE persons ADD COLUMN deletion_by UUID REFERENCES persons(id);
CREATE INDEX persons_deletion_idx ON persons (deletion_at) WHERE deletion_at IS NOT NULL;

-- Arxivlashdan oldingi holat (tiklash kerak bo'lsa nimani qaytarishni bilish uchun)
CREATE TABLE tenant_archives (
    admin_id    UUID PRIMARY KEY REFERENCES persons(id),
    archived_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    snapshot    JSONB NOT NULL
);
