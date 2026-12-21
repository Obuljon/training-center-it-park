-- Kalit bepul tarifdami (Gemini/Mistral bepul limiti va h.k.) — faqat belgi, tanlashga ta'sir qilmaydi.
ALTER TABLE api_keys ADD COLUMN is_free BOOLEAN NOT NULL DEFAULT FALSE;
