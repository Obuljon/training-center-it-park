-- API kalitlar: bir provayderdan bir nechta nomli kalit (kelajakdagi AI agentlar tanlab ishlatadi).
-- Faqat sun'iy intellekt provayderlari. Eski Azure Speech kalitlari (hali hech qayerda ishlatilmagan) olib tashlanadi.
DELETE FROM api_keys WHERE provider NOT IN ('anthropic');
ALTER TABLE api_keys DROP CONSTRAINT api_keys_provider_check;
ALTER TABLE api_keys ADD CONSTRAINT api_keys_provider_check
    CHECK (provider IN ('anthropic', 'openai', 'gemini', 'mistral', 'deepseek'));
DROP INDEX api_keys_owner_provider_uniq;
ALTER TABLE api_keys DROP COLUMN extra;
ALTER TABLE api_keys ADD COLUMN label TEXT NOT NULL DEFAULT 'Asosiy';
ALTER TABLE api_keys ADD COLUMN is_default BOOLEAN NOT NULL DEFAULT FALSE;
ALTER TABLE api_keys ALTER COLUMN label DROP DEFAULT;
UPDATE api_keys SET is_default = TRUE;
-- Nom egasi ichida takrorlanmaydi; har (egasi, provayder) uchun bittagina default
CREATE UNIQUE INDEX api_keys_label_uniq
    ON api_keys (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), lower(label));
CREATE UNIQUE INDEX api_keys_default_uniq
    ON api_keys (COALESCE(tenant_id, '00000000-0000-0000-0000-000000000000'::uuid), provider) WHERE is_default;
