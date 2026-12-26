-- ORDER-INTAKE-ENGINE: raw customer input -> validated items, with metadata (ADR 065 to 070).
CREATE TABLE intake_parses (
    id              uuid PRIMARY KEY,
    bot_id          uuid NOT NULL REFERENCES bots(id) ON DELETE CASCADE,
    event_id        text NOT NULL,                 -- idempotency: a retried event never calls the model twice
    input_type      text NOT NULL CHECK (input_type IN ('text','voice')),
    raw_text        text,                          -- cleared after 90 days (purge loop)
    channel         text NOT NULL,
    conversation_id text NOT NULL,
    customer_name   text,
    status          text NOT NULL CHECK (status IN ('ok','unclear','fallback')),
    reason          text,                          -- why fallback: disabled, limit, provider_down, timeout, provider_error, bad_output, no_catalog
    items           jsonb,                         -- the model's items after strict validation
    lines           jsonb NOT NULL DEFAULT '[]',   -- resolved {product_id, qty_milli}
    problems        jsonb NOT NULL DEFAULT '[]',
    confidence      real,                          -- share of items resolved to catalog products (0 to 1)
    provider        text,
    model           text,
    prompt_version  text NOT NULL,
    llm_called      boolean NOT NULL DEFAULT false,
    latency_ms      int,
    tokens_in       int,
    tokens_out      int,
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (bot_id, event_id)
);
CREATE INDEX intake_parses_bot_called_idx ON intake_parses(bot_id, created_at) WHERE llm_called;

ALTER TABLE orders ADD COLUMN intake_parse_id uuid REFERENCES intake_parses(id) ON DELETE SET NULL;
