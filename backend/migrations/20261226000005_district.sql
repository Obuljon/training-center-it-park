-- Tuman (filial): guruh qaysi tumanda o'tishi; chatbot mehmonning qulay tumanini ham yozadi
ALTER TABLE groups ADD COLUMN district TEXT CHECK (district IS NULL OR char_length(district) BETWEEN 1 AND 60);
ALTER TABLE chat_interests ADD COLUMN district TEXT CHECK (district IS NULL OR char_length(district) BETWEEN 1 AND 60);
CREATE INDEX groups_district_idx ON groups (district) WHERE district IS NOT NULL;
