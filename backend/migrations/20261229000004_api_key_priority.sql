-- AI kalitlar navbati: kichik raqam birinchi. Boshlang'ich tartib — paneldagi avvalgi ro'yxat.
ALTER TABLE api_keys ADD COLUMN priority INT NOT NULL DEFAULT 0;

UPDATE api_keys k SET priority = o.n
FROM (SELECT id, row_number() OVER (PARTITION BY tenant_id ORDER BY provider, created_at, id) AS n FROM api_keys) o
WHERE o.id = k.id;
