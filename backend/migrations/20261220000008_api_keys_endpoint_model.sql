-- Har kalit uchun ixtiyoriy murojaat manzili (to'liq URL) va standart model.
-- NULL — provayderning standart manzili/modeli ishlatiladi.
ALTER TABLE api_keys
    ADD COLUMN endpoint TEXT CHECK (endpoint IS NULL OR char_length(endpoint) <= 300),
    ADD COLUMN model    TEXT CHECK (model IS NULL OR char_length(model) <= 80);
