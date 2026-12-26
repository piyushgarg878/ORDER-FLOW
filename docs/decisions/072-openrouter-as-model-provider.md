# 072. OpenRouter as the model provider
Status: Accepted · Date: 2026-12-26 · Extends [066](066-model-provider-configurable-key-via-secure-path.md)
## Context
Piyush will use OpenRouter for the ORDER-INTAKE-ENGINE. OpenRouter speaks the OpenAI chat-completions API (`https://openrouter.ai/api/v1/chat/completions`) and routes each request to one of several hosting endpoints per model.
## Options
1. Use the existing `openai` provider with `INTAKE_BASE_URL` set. Works, but structured outputs are supported per endpoint, so a request can be routed to an endpoint that ignores the JSON schema.
2. A named `openrouter` provider that reuses the OpenAI-compatible client, with the default base URL, an `X-Title` header, and `provider.require_parameters: true` so only endpoints that support our `json_schema` request are used.
## Decision
Option 2: `INTAKE_PROVIDER=openrouter`, default base `https://openrouter.ai/api`, model required (`INTAKE_MODEL`, an OpenRouter id such as `google/gemini-2.5-flash-lite`). The response is validated exactly as for every provider (ADR 067, 068), so a routing surprise still cannot produce a bad order. The provider name is stored per parse, but the underlying hosting endpoint that OpenRouter chose is not. The `Configure server env` workflow gets the `openrouter` choice and rejects model ids containing characters other than letters, digits and `._:/-`.
## Model choice (as of 2026-12-26, from OpenRouter's model list, structured-output support required)
Recommended `google/gemini-2.5-flash-lite` (about US$0.05 per million input tokens and US$0.20 per million output): cheap, handles Hindi and Hinglish well, supports structured outputs. Alternatives: `mistralai/mistral-small-3.2-24b-instruct`, `openai/gpt-oss-20b`, `deepseek/deepseek-v4-flash`. A parse sends roughly a thousand tokens, so cost is on the order of a hundredth of a cent per message. Prices change; check the models page before relying on them, and compare two models on real messages before settling.
## Consequences
No new client code path beyond two request fields. Data is processed by OpenRouter and the endpoint it routes to; that must be acceptable for customer order text (a zero-data-retention setting on the OpenRouter account is advisable). Model quality varies by model and by endpoint, so keep an eye on the `bad_output` and `unclear` rates in `intake_parses`.
