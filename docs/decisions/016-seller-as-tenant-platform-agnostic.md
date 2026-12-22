# 016. Seller as the tenant; platform-agnostic, connectors later
Status: Proposed · Date: 2026-12-22
## Context
Piyush clarified that the product is not tied to physical shops. Any seller can use it, for example someone who also sells on Shopify.
## Options
1. Keep "shop" as the tenant and assume a physical store.
2. Make **seller** (an account) the tenant; the type of business and sales channel are data, not structure.
3. Model each sales platform as its own kind of tenant.
## Decision
Option 2. Tables use `seller` and `seller_id`. Collector templates (products, stock, prices, business info) are neutral. Fields such as `sku`, `external_id` and `source` are optional on records so that connectors (Shopify, CSV, Sheets, a POS export) can sync into the same context store later without schema changes. Connectors are out of scope for module one and are their own modules.
## Reason and trade-offs
Cheap now, avoids a rename later. Cost: neutral wording in templates, and the order module will need a notion of channel when it arrives.
