-- Telegram yuboruvchi akkauntni admin paneldan ulash (docs/telegram-account.md, A variant).
-- API so'rovni shu yagona qatorga yozadi, notifier (TDLib) uni bajarib holatni shu yerga qaytaradi.
-- `payload` (telefon/kod/parol) notifier o'qishi bilan DARHOL NULL qilinadi va hech qachon logga yozilmaydi.
CREATE TABLE telegram_auth (
    id                    SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    state                 TEXT NOT NULL DEFAULT 'disconnected'
                          CHECK (state IN ('disconnected', 'wait_phone', 'wait_code', 'wait_password', 'ready', 'error')),
    -- bajarilmagan so'rov: send_phone | send_code | send_password | logout (bajarilgach NULL)
    request               TEXT CHECK (request IN ('send_phone', 'send_code', 'send_password', 'logout')),
    payload               TEXT,
    account_name          TEXT,
    account_username      TEXT,
    -- oxirgi 4 raqamdan boshqasi yashirin
    account_phone_masked  TEXT,
    password_hint         TEXT,
    -- xato kodi (panel tarjima qiladi): phone_invalid, phone_banned, code_invalid, code_expired,
    -- password_invalid, flood, unsupported, other
    error_code            TEXT,
    retry_after           TIMESTAMPTZ,
    -- notifier har soniyada yangilaydi: eskirgan bo'lsa notifier ishlamayapti
    heartbeat_at          TIMESTAMPTZ,
    updated_by            UUID REFERENCES persons(id) ON DELETE SET NULL,
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (payload IS NULL OR request IS NOT NULL)
);
INSERT INTO telegram_auth (id) VALUES (1);
