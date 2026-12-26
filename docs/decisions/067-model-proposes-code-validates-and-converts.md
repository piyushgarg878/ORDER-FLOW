# 067. The model returns items only; code resolves products, converts units and validates
Status: Accepted · Date: 2026-12-26 · Applies [010](010-llm-proposes-code-commits.md), [061](061-llm-proposes-code-commits-for-orders.md)
## Context
The model must produce "structured JSON for the items only". Prices, totals, metadata and unit arithmetic are things a model gets wrong or could be talked into changing.
## Decision
The model gets the shop's catalog under short keys (`p1`, `p2`, never internal ids) and returns, per item, `{text, product (key or null), quantity, unit}`. Code then: looks the key up in the catalog slice that was sent (anything else is "unknown"), converts units (g to kg, ml to l, dozen to pieces; a mismatch such as kg of a packet item is a question), range-checks quantity (greater than 0, at most 100,000), merges duplicate products, and turns the result into `{product_id, qty_milli}` lines. Prices and totals still come from the catalog when the order is created (ADR 063). A parse is `ok` only when every item resolved; otherwise `unclear` and the customer is asked, with no partial order.
## Consequences
A model mistake can at worst pick the wrong catalog item or quantity, which the owner confirmation still catches. Model-side unit arithmetic is never trusted. Confidence is structural for now (share of items resolved to catalog products); a calibrated score needs labelled data.
