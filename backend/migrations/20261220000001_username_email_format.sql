-- Login endi email ko'rinishida ham bo'la oladi: kichik lotin harf, raqam, _ . - @ ; 3–64 belgi
ALTER TABLE persons DROP CONSTRAINT persons_username_format;
ALTER TABLE persons ADD CONSTRAINT persons_username_format
    CHECK (username IS NULL OR username ~ '^[a-z0-9_.@-]{3,64}$');
