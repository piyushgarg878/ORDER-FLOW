-- Core schema (ADR 019, 020, 021, 022, 027). Tenant = account.
CREATE TABLE accounts (
    id            uuid PRIMARY KEY,
    email         text NOT NULL UNIQUE,
    password_hash text NOT NULL,
    status        text NOT NULL DEFAULT 'active',
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    id_hash    text PRIMARY KEY,           -- sha256 of the cookie value
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sessions_account_idx ON sessions(account_id);

CREATE TABLE bots (
    id         uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    bot_type   text NOT NULL,
    name       text NOT NULL,
    status     text NOT NULL DEFAULT 'draft'
               CHECK (status IN ('draft','linking','active','paused','error')),
    config     jsonb NOT NULL DEFAULT '{}'::jsonb,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX bots_account_idx ON bots(account_id, created_at DESC);

-- One row per linked channel of a bot. `channel` is the adapter key (ADR 027).
CREATE TABLE bot_channels (
    id                  uuid PRIMARY KEY,
    bot_id              uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    channel             text NOT NULL,
    external_id         text NOT NULL,       -- e.g. Telegram bot id
    display_name        text,                -- e.g. @username
    token_enc           bytea NOT NULL,      -- AES-256-GCM, nonce || ciphertext
    webhook_secret_hash text NOT NULL UNIQUE,-- sha256 hex of the per-bot secret
    link_step           text NOT NULL DEFAULT 'waiting'
                        CHECK (link_step IN ('waiting','created','webhook_set','live')),
    created_at          timestamptz NOT NULL DEFAULT now(),
    UNIQUE (bot_id, channel),
    UNIQUE (channel, external_id)
);

-- Inbox + job queue in one table (ADR 009, 022, 025). Dedupe key makes
-- channel retries harmless.
CREATE TABLE inbound_events (
    id              uuid PRIMARY KEY,
    bot_id          uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    channel         text NOT NULL,
    event_id        text NOT NULL,
    message         jsonb NOT NULL,          -- normalized Message
    status          text NOT NULL DEFAULT 'pending'
                    CHECK (status IN ('pending','processing','done','failed')),
    attempts        int  NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now(),
    last_error      text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (bot_id, channel, event_id)
);
CREATE INDEX inbound_events_queue_idx ON inbound_events(next_attempt_at) WHERE status = 'pending';
