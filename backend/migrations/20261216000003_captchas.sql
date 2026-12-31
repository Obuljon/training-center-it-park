-- Rasmli captcha: 5 belgili javob, 5 daqiqa amal qiladi, bir marta ishlatiladi
-- (tekshirilganda — to'g'ri yoki noto'g'ri — darhol o'chiriladi).
CREATE TABLE captchas (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    answer      TEXT NOT NULL,
    expires_at  TIMESTAMPTZ NOT NULL DEFAULT now() + interval '5 minutes',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX captchas_expires_idx ON captchas(expires_at);
