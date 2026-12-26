-- Web chat widget channel (ADR 052 to 056).
-- Per-channel settings: for `web` it holds title, greeting, colour, allowed origins.
ALTER TABLE bot_channels ADD COLUMN settings jsonb NOT NULL DEFAULT '{}'::jsonb;

-- Anonymous visitor sessions. Only the hash of the bearer token is stored (ADR 054).
CREATE TABLE web_sessions (
    id           uuid PRIMARY KEY,           -- doubles as the conversation id sent to n8n
    bot_id       uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    token_hash   text NOT NULL UNIQUE,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX web_sessions_bot_idx ON web_sessions(bot_id);
CREATE INDEX web_sessions_seen_idx ON web_sessions(last_seen_at);

-- Both directions of the conversation; the outbox the widget polls (ADR 052).
CREATE TABLE web_messages (
    id         bigserial PRIMARY KEY,
    session_id uuid NOT NULL REFERENCES web_sessions(id) ON DELETE CASCADE,
    direction  text NOT NULL CHECK (direction IN ('in','out')),
    text       text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX web_messages_session_idx ON web_messages(session_id, id);
