-- Order intake (ADR 059 to 064). Tenant = bot (and through it, the account).
-- Money is integer minor units (paise); quantities are integer thousandths.
ALTER TABLE bots ADD COLUMN order_seq int NOT NULL DEFAULT 0;

CREATE TABLE products (
    id          uuid PRIMARY KEY,
    bot_id      uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    name        text NOT NULL,
    aliases     text[] NOT NULL DEFAULT '{}',
    unit        text NOT NULL DEFAULT 'pc',
    price_minor bigint NOT NULL CHECK (price_minor >= 0),
    active      boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX products_bot_name_idx ON products(bot_id, lower(name));

CREATE TABLE orders (
    id              uuid PRIMARY KEY,
    bot_id          uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    number          int  NOT NULL,                 -- per-bot, shown to people
    event_id        text NOT NULL,                 -- inbound event that created it (idempotency)
    channel         text NOT NULL,
    conversation_id text NOT NULL,
    customer_name   text,
    items           jsonb NOT NULL,                -- price snapshot taken from the catalog
    total_minor     bigint NOT NULL,
    currency        text NOT NULL DEFAULT 'INR',
    status          text NOT NULL DEFAULT 'pending_owner'
                    CHECK (status IN ('pending_owner','confirmed','rejected')),
    created_at      timestamptz NOT NULL DEFAULT now(),
    decided_at      timestamptz,
    decided_by      text,
    UNIQUE (bot_id, number),
    UNIQUE (bot_id, event_id)
);
CREATE INDEX orders_bot_created_idx ON orders(bot_id, created_at DESC);

-- Chats allowed to confirm orders for a bot (any channel).
CREATE TABLE bot_owners (
    bot_id          uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    channel         text NOT NULL,
    conversation_id text NOT NULL,
    name            text,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (bot_id, channel, conversation_id)
);

-- Single-use, short-lived pairing codes; only the hash is stored.
CREATE TABLE owner_codes (
    code_hash  text PRIMARY KEY,
    bot_id     uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    used_at    timestamptz
);
