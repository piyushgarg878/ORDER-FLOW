# 0001: The product is named "Order Flow", not "AgentFlow"

Status: accepted (2026-12-22)

## Context
The design mockups used the working name "AgentFlow". The product today does one thing: it takes, checks and confirms shop orders over chat. Piyush pointed out that the name should say that, and that a broader name only makes sense once the platform has AI automations in several domains.

## Options
1. Keep "AgentFlow" for the product now. Broad and future-proof, but it hides what the product does and promises domains that do not exist.
2. Call the product "Order Flow" now, and reserve "AgentFlow" for a later multi-domain platform. Clear to shop owners today; a later rename is a deliberate, planned step.
3. Use both now (AgentFlow platform, Order Flow module). Adds a layer of branding with only one module behind it.

## Decision
Option 2. The product, UI, page titles, metadata and docs say "Order Flow". "AgentFlow" is reserved for a future platform that hosts several domains. The first bot type is the "Order Flow bot".

## Consequences
- Display name is "Order Flow" (two words). Technical identifiers keep the hyphenated form: repo `ORDER-FLOW`, package `order-flow-frontend`, bot type key `order_flow`, AWS resource `order-flow-ec2-power`. No migration needed.
- The design artifact and frontend copy were updated to match.
- If the multi-domain platform happens, Order Flow becomes one module under it; revisit this ADR then.
