# 075: Ambiguous items are decided in code, and a wrong unit gets the catalog unit

## Context
Live checks of the ORDER-INTAKE-ENGINE showed two gaps. "2 soap" with Dove Soap and Lux Soap in the catalog could be ordered as both products, because the model sometimes emits one line per candidate instead of returning `null`. And "2 kg milk" for a product sold per litre was refused with a terse "sold by l", which did not tell the customer what to type.

## Options
1. Tighten the prompt only. Cheap, but model output is untrusted (ADR 068) and prompts drift between models.
2. Ask the model to return a list of candidates. Changes the schema and trusts the model again.
3. Code checks each line against the catalog: if the customer's words fit two or more products equally (all words contained, none named exactly), the line becomes an `ambiguous` problem with the product names, whatever the model said.

## Choice
Option 3 for ambiguity (`validate::ambiguous_options`), applied both to lines the model mapped and to lines it returned as `null`. An exact name or alias match always wins, so "dove soap" is never ambiguous. For units, the n8n reply now names the product, its catalog unit in words and an example ("Doodh is sold per packet ... for example `2 packet Doodh`"). Unit conversion stays strict: kg is never guessed into litres, because density differs by product.

## Reason
Same rule as ADR 067/068: the model proposes, code decides. The customer gets one clear question instead of a wrong order, and the owner never has to cancel a doubled soap order. Cost: one more pass over the (max 200 item) catalog slice per line, microseconds.

## Failure modes
A customer word that legitimately names a family ("soap" when only one soap is stocked) still resolves, since a single fit is not ambiguous. A catalog with near-duplicate names will produce more questions, which is the safe direction.
