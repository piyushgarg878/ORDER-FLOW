# 066. Model provider and model are configuration; the key uses the secure server path
Status: Accepted · Date: 2026-12-26
## Context
Piyush will provide the LLM and a cheaper model is enough. The provider is not chosen yet, and the key must never appear in chat or git.
## Options
1. One hard-coded provider. Simple, but a wrong guess costs a code change.
2. A provider trait with two implementations: Anthropic Messages (forced tool call gives schema-shaped arguments) and OpenAI-compatible chat completions with structured outputs (covers OpenAI and most hosted or self-hosted compatible servers). Chosen by `INTAKE_PROVIDER`.
## Decision
Option 2. Settings: `INTAKE_PROVIDER` (`anthropic` or `openai`), `INTAKE_MODEL` (default `claude-haiku-5-5` for anthropic; required for openai), `INTAKE_API_KEY`, optional `INTAKE_BASE_URL`, `INTAKE_DAILY_LIMIT` (default 300 calls per shop per 24 h) and `INTAKE_TIMEOUT_SECS` (default 8). With no provider or key the engine is off and every message goes to the rule-based parser. The key travels exactly like `DATABASE_URL` (ADR 040): a GitHub environment secret `INTAKE_API_KEY`, handed to the box as a short-lived SecureString by the Configure server env workflow, written to `backend.env` (mode 600), never printed. Provider and model are workflow inputs.
## Consequences
Switching model or provider is a workflow run, not a code change. The key lives only in GitHub's secret store and the server file. Only the two API shapes are supported; another provider needs a small new implementation of the `Llm` trait.
