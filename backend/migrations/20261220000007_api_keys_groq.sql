-- Groq (OpenAI formatidagi tez bepul provayder) kalitlari
ALTER TABLE api_keys DROP CONSTRAINT api_keys_provider_check;
ALTER TABLE api_keys ADD CONSTRAINT api_keys_provider_check
    CHECK (provider IN ('anthropic', 'openai', 'gemini', 'mistral', 'deepseek', 'groq'));
