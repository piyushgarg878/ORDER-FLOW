# 015. Hosted Postgres on Neon's free tier
Status: Accepted (2026-12-25, Piyush: "neon free is ok") · Date: 2026-12-22 · Supersedes [003](003-postgres-as-datastore.md)
## Context
Piyush will use a free hosted Postgres instead of running it on the 2 GB EC2 box. That frees about 150 to 250 MB of RAM for n8n. The server runs in AWS ap-southeast-2 (Sydney), so latency to the database matters, and the free plan must survive a quiet, early-stage product. Limits below come from each vendor's pricing page read on 2026-12-22 and should be re-checked at signup.

## Options compared (free plans)

| | Neon Free | Supabase Free |
|---|---|---|
| Storage | 1 GB per project | 500 MB database |
| Compute | Up to 2 CU, 100 CU-hours a month per project | Shared CPU, 500 MB RAM |
| Idle behaviour | Scales to zero after 5 minutes (cannot be disabled on free); wakes on the next query | **Paused after 1 week of inactivity**; needs a manual restore from the dashboard |
| Projects | 100 | 2 active |
| Connection pooling | Built-in PgBouncer pooler, up to 10,000 client connections (use the `-pooler` host) | Pooler available (Supavisor); limits depend on compute size |
| Backups | Instant restore window up to 6 hours or 1 GB of changes on free | No scheduled backups on Free; daily backups start on Pro |
| Row Level Security | Plain Postgres, supported | Supported, and central to its product |
| Extras | Branching; plain Postgres only | Auth, storage, realtime, APIs (we would not use them) |
| Paid step up | Pay for usage, no fixed minimum | Pro about US$25 a month |
| Region near Sydney | Offers AWS regions in Asia Pacific including Sydney and Singapore (confirm in console) | Offers Sydney and Singapore (confirm in console) |

## Decision
**Neon Free**, in the AWS Sydney region if offered (else Singapore), through the pooled endpoint. Keep an exit: we use only plain Postgres features (`pg_trgm`, JSONB, later `pgvector`), so `pg_dump` and restore to Supabase, RDS or a self-hosted instance works.

## Reason and trade-offs
- Supabase's pause after a week of inactivity is the deciding risk: an early product with a few sellers will have quiet weeks, and a paused database means a silent outage until someone clicks restore. Neon wakes by itself.
- Neon's scale to zero costs a cold start (typically under a second; to be measured in phase 0). The webhook design already answers Telegram immediately and processes from an inbox (ADR 009), so a cold start only delays the reply.
- Neither free tier gives us real backups. The plan was our own daily `pg_dump` to object storage plus a restore test; **Piyush deferred this on 2026-12-25** (ADR 018). Until then only Neon's short instant-restore window protects the data, which is acceptable while there is no real seller data.
- Capacity: 1 GB holds a few hundred sellers at 3 to 5 MB each. The 100 CU-hour compute cap is fine for sporadic bot traffic but not for a database kept awake by polling, so no heartbeat queries and batched reminder jobs.
- n8n opens a connection per execution; the pooled endpoint absorbs that. We avoid session-level state (`SET` without `LOCAL`), which pooling breaks. Our functions take `seller_id` explicitly (ADR 007), so this fits.
- Data residency and vendor risk: free tiers can change. Mitigation: the exit path above and a quarterly check of limits.
- Upgrade trigger: storage over 70 percent, or compute hours over 70 percent of the monthly cap, moves us to a paid plan (usage-based on Neon).
