-- Landing chatbot qaysi kalit bilan javob berishi: faqat owner'ning umumiy (tenant_id IS NULL) kaliti, ko'pi bilan bitta.
ALTER TABLE api_keys ADD COLUMN use_for_chat BOOLEAN NOT NULL DEFAULT FALSE;
CREATE UNIQUE INDEX api_keys_chat_uniq ON api_keys ((TRUE)) WHERE use_for_chat AND tenant_id IS NULL;
ALTER TABLE api_keys ADD CONSTRAINT api_keys_chat_owner_only CHECK (NOT use_for_chat OR tenant_id IS NULL);
