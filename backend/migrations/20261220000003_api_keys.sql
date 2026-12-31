-- Tashqi xizmat API kalitlari (admin panelning "Sozlamalar → API kalitlar" bo'limi).
-- tenant_id = kalit egasi bo'lgan ADMIN'ning id'si; NULL — owner'ning umumiy kaliti.
-- Kalit AES-256-GCM bilan shifrlangan (nonce || ciphertext); ochiq matn bazada ham, log'da ham yo'q.
CREATE TABLE api_keys (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id   UUID REFERENCES persons(id) ON DELETE CASCADE,
    provider    TEXT NOT NULL CHECK (provider IN ('anthropic', 'azure_speech')),
    secret      BYTEA NOT NULL,
    hint        TEXT NOT NULL,          -- kalitning oxirgi 4 belgisi (ko'rsatish uchun)
    extra       TEXT,                   -- maxfiy bo'lmagan qo'shimcha qiymat (Azure mintaqasi)
    updated_by  UUID REFERENCES persons(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX api_keys_owner_provider_uniq
    ON api_keys (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), provider);
