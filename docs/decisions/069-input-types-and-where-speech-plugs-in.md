# 069. Input type field now, speech-to-text later
Status: Accepted · Date: 2026-12-26
## Context
Input is text now; speech comes later.
## Decision
The route takes `input: {type, text}` with type `text` or `voice`, stored as `input_type`. `voice` currently answers `fallback` with reason `unsupported_input` and the workflow replies "please type your order". Speech-to-text will be one step in front of the model: a `Transcriber` that turns a channel voice file into text (the adapter already exposes `media.file_id`), after which the text path is unchanged. The raw audio is not stored; the transcript is kept as `raw_text`.
## Consequences
Adding speech touches the adapter download and one function in the engine, not the validation, storage or n8n contract. The STT provider and its cost are a separate decision.
