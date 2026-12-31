-- Chatbot kaliti: owner ham, admin ham tanlay oladi; butun tizimda baribir bittagina kalit.
ALTER TABLE api_keys DROP CONSTRAINT api_keys_chat_owner_only;
DROP INDEX api_keys_chat_uniq;
CREATE UNIQUE INDEX api_keys_chat_uniq ON api_keys ((TRUE)) WHERE use_for_chat;
