# 033. Stay on Docker Compose on EC2, defer ECS

Status: Accepted · Date: 2026-12-25

## Context
The app (Rust backend, Next.js frontend, n8n) runs on a single EC2 instance at `/opt/order-flow`. We need a deploy target for CI/CD now. Traffic is small, there is one shop-owner audience, and cost matters.

## Options
1. Docker Compose on the existing EC2 box. Simple, cheap, already in place; single point of failure and brief downtime on deploy.
2. ECS (Fargate or EC2). Managed rolling deploys and self-healing, but adds load balancer, task definitions, IAM and a monthly cost well above the single box.
3. Kubernetes. Far more than this workload needs.

## Decision
Option 1. CI builds images and pushes them to GHCR tagged by commit SHA; a deploy script on the server pulls that tag, runs `docker compose up -d`, health-checks, and rolls back to the previous tag on failure. Using immutable SHA-tagged images keeps a later move to ECS cheap, because the same images can be used there.

## Consequences
- Cost stays at one instance.
- Deploys cause a few seconds of downtime per service; there is no automatic failover if the box dies (mitigated by documented rebuild steps).
- Revisit ECS when any of these hold: we need zero-downtime deploys for paying customers, one box can no longer carry the load, we need more than one instance, or an outage of the box becomes unacceptable.
