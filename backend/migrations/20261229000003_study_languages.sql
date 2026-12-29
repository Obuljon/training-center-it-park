-- Til kurslari: o'rgatiladigan til (NULL — til kursi emas) va turk/koreys ovozlari
ALTER TABLE courses ADD COLUMN study_language TEXT CHECK (study_language IN ('en', 'ru', 'tr', 'ko'));

ALTER TABLE tts_voices DROP CONSTRAINT tts_voices_lang_check;
ALTER TABLE tts_voices ADD CONSTRAINT tts_voices_lang_check CHECK (lang IN ('uz', 'en', 'ru', 'tr', 'ko'));
