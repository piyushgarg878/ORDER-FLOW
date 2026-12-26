#!/usr/bin/env bash
# Small, named, repeatable server tasks, run as root through SSM by .github/workflows/server-ops.yml.
#   status        read-only health picture (no secrets)
#   tunnel-route  publish api.eightbytes.space through the Cloudflare tunnel -> localhost:8080
#   frontend-mode which API mode the running frontend image was built with (mock or http)
#   backend-logs  last 80 lines of the backend container log (it never logs secrets)
#   login-probe   send a bogus login to the backend, the frontend proxy and the public URL; prints HTTP codes only
#   retire-old-frontend  remove the on-box-build `frontend` service from the main compose file (CI deploys it now)
#   n8n-env       pass the HMAC secret and the two code-node settings into the n8n container, restart n8n
#   n8n-import    import backend/n8n/order-intake-workflow.json into n8n, activate it, retire the old echo workflow, restart n8n, probe the webhook
#   n8n-status    list n8n workflows and probe the inbound webhook path (HTTP codes only)
# Every change keeps a timestamped backup, validates before applying, and is safe to run twice.
set -euo pipefail

BASE=/opt/order-flow
TASK="${1:?task}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ts() { date -u +%Y%m%dT%H%M%SZ; }

code() { curl -s -o /dev/null -m 8 -w '%{http_code}' "$1" 2>/dev/null || echo "---"; }

task_status() {
  echo "== containers"; docker ps --format '{{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}'
  echo "== tunnel service"; systemctl is-active cloudflared-order-flow || true
  echo "== local health (HTTP status)"
  echo "backend  127.0.0.1:8080/health  $(code http://127.0.0.1:8080/health)"
  echo "n8n      127.0.0.1:5678/healthz $(code http://127.0.0.1:5678/healthz)"
  echo "frontend 127.0.0.1:3000/        $(code http://127.0.0.1:3000/)"
  echo "== public (via Cloudflare)"
  for u in https://agentflow.eightbytes.space/ https://n8n.eightbytes.space/healthz https://api.eightbytes.space/health; do echo "$u  $(code "$u")"; done
  echo "== tunnel ingress hostnames"; grep -E 'hostname:|service:' "$BASE/cloudflared/config.yml" | sed 's/^ *//' | paste -sd' ' | sed 's/- hostname/\n- hostname/g'
  echo "== frontend image/mode"; docker inspect --format '{{.Name}} created {{.Created}}' "$(docker ps -q --filter name=frontend | head -1)" 2>/dev/null || echo "no frontend container"
  echo "== n8n env passthrough present?"; grep -c 'ORDERFLOW_HMAC_SECRET' "$BASE/docker-compose.yml" || true
  echo "== resources"; free -m | sed -n '1,2p'; df -h / | tail -1
  echo "== last deploys"; tail -n 4 "$BASE/deploys.log" 2>/dev/null || echo "none"
}

task_tunnel_route() {
  local cfg="$BASE/cloudflared/config.yml" host=api.eightbytes.space
  if grep -q "hostname: $host" "$cfg"; then echo "ingress for $host already present"; else
    cp -p "$cfg" "$cfg.bak.$(ts)"
    python3 - "$cfg" "$host" <<'PY'
import sys
p, host = sys.argv[1], sys.argv[2]
lines = open(p).read().split("\n")
out, done = [], False
for l in lines:
    if not done and l.strip().startswith("- service: http_status:404"):
        out += [f"  - hostname: {host}", "    service: http://localhost:8080"]; done = True
    out.append(l)
if not done: sys.exit("no catch-all 404 rule found; edit by hand")
open(p, "w").write("\n".join(out))
PY
    cloudflared tunnel --config "$cfg" ingress validate
    echo "ingress added"
  fi
  # DNS route needs the login cert of the user who ran `cloudflared tunnel login`.
  sudo -u ec2-user -H cloudflared tunnel route dns order-flow "$host" 2>&1 | sed 's/^/dns: /' || true
  systemctl restart cloudflared-order-flow; sleep 5; systemctl is-active cloudflared-order-flow
}

task_frontend_mode() {
  local c; c="$(docker ps -q --filter name=frontend-frontend | head -1)"
  [ -n "$c" ] || { echo "no running frontend container"; return 1; }
  echo "image: $(docker inspect --format '{{.Config.Image}}' "$c")"
  echo "created: $(docker inspect --format '{{.Created}}' "$c")"
  # The mock client lives in the bundle only when it was built in mock mode (dead code is removed otherwise).
  local n; n="$(docker exec "$c" sh -c 'grep -rl "orderflow.mock.v1" .next/static .next/server 2>/dev/null | wc -l')"
  echo "files containing the mock client: $n   (0 = built in http mode, >0 = mock mode)"
  echo "files calling /api/auth/login: $(docker exec "$c" sh -c 'grep -rl "/auth/login" .next/static 2>/dev/null | wc -l')"
  echo "deployed frontend image tag file: $(cat "$BASE/frontend/current_image" 2>/dev/null)"
}

task_backend_logs() {
  docker logs --tail 80 "$(docker ps -q --filter name=backend-backend | head -1)" 2>&1 | sed 's/^/  /'
}

task_login_probe() {
  local body='{"email":"probe@invalid.example","password":"not-a-real-password"}' u
  for u in http://127.0.0.1:8080/auth/login http://127.0.0.1:3000/api/auth/login https://agentflow.eightbytes.space/api/auth/login https://api.eightbytes.space/auth/login; do
    printf '%s  ->  ' "$u"
    curl -s -m 10 -o /tmp/probe.out -w '%{http_code} ' -H 'Content-Type: application/json' -d "$body" "$u" || printf '000 '
    head -c 120 /tmp/probe.out 2>/dev/null | tr '\n' ' '; echo
  done
  rm -f /tmp/probe.out
  echo "expected for a wrong login: 401 'Not signed in' on all four (404/502/000 means that hop is broken)"
}

task_retire_old_frontend() {
  local f="$BASE/docker-compose.yml"
  if ! grep -q '^  frontend:' "$f"; then echo "no old frontend service in $f"; return 0; fi
  cp -p "$f" "$f.bak.$(ts)"
  python3 - "$f" <<'PY'
import sys, re
p = sys.argv[1]
lines = open(p).read().split("\n")
out, skipping = [], False
for l in lines:
    if re.match(r"^  frontend:\s*$", l):
        skipping = True; continue
    if skipping and re.match(r"^  \S", l):   # next sibling service at the same indent
        skipping = False
    if skipping and re.match(r"^\S", l):    # next top-level key
        skipping = False
    if not skipping:
        out.append(l)
open(p, "w").write("\n".join(out))
PY
  cd "$BASE"
  docker compose config -q && echo "compose file valid, old frontend service removed"
}

task_n8n_env() {
  local f="$BASE/docker-compose.yml"
  if grep -q 'ORDERFLOW_HMAC_SECRET' "$f"; then echo "compose already passes ORDERFLOW_HMAC_SECRET"; else
    grep -q '^ORDERFLOW_HMAC_SECRET=.' "$BASE/.env" || { echo "ORDERFLOW_HMAC_SECRET missing in .env: run Configure server env first"; exit 1; }
    cp -p "$f" "$f.bak.$(ts)"
    python3 - "$f" <<'PY'
import sys
p = sys.argv[1]
lines = open(p).read().split("\n")
out, done = [], False
for l in lines:
    out.append(l)
    if not done and l.strip() == "- N8N_PORT=5678":
        ind = l[: len(l) - len(l.lstrip())]
        out += [ind + "- ORDERFLOW_HMAC_SECRET=${ORDERFLOW_HMAC_SECRET}",
                ind + "- N8N_BLOCK_ENV_ACCESS_IN_NODE=false",
                ind + "- NODE_FUNCTION_ALLOW_BUILTIN=crypto"]; done = True
if not done: sys.exit("anchor '- N8N_PORT=5678' not found in the n8n service; edit by hand")
open(p, "w").write("\n".join(out))
PY
  fi
  cd "$BASE"
  docker compose config -q && echo "compose file valid"
  docker compose up -d n8n
  sleep 15; echo "n8n health: $(code http://127.0.0.1:5678/healthz)"
}

N8N_WF_ID=orderflowInbound01
N8N_OLD_WF_ID=orderflowEcho01   # retired by ADR 060: it listens on the same path
N8N_HOOK=http://127.0.0.1:5678/webhook/orderflow-inbound

n8n_probe() {
  # Unsigned request: a live workflow answers (its Code node rejects the missing signature);
  # 404 means the workflow is not active, 000 means n8n is down. Nothing secret is sent or printed.
  printf 'inbound webhook (unsigned probe, 404 = inactive): %s\n' "$(curl -s -o /dev/null -m 10 -w '%{http_code}' -H 'Content-Type: application/json' -d '{}' "$N8N_HOOK" || echo 000)"
}

task_n8n_status() {
  local c; c="$(docker ps -q --filter name=n8n | head -1)"
  [ -n "$c" ] || { echo "no running n8n container"; return 1; }
  echo "== workflows (id|name)"; docker exec "$c" n8n list:workflow 2>&1 | grep -v 'license SDK' | sed 's/^/  /'
  echo "== active workflow ids"; docker exec "$c" n8n list:workflow --active=true 2>&1 | grep -v 'license SDK' | sed 's/^/  /' || true
  n8n_probe
}

task_n8n_import() {
  local c f="$ROOT/backend/n8n/order-intake-workflow.json"
  c="$(docker ps -q --filter name=n8n | head -1)"
  [ -n "$c" ] || { echo "no running n8n container"; return 1; }
  [ -f "$f" ] || { echo "workflow file missing in bundle"; return 1; }
  grep -q 'ORDERFLOW_HMAC_SECRET' "$BASE/docker-compose.yml" || { echo "run n8n-env first"; return 1; }
  docker cp "$f" "$c:/tmp/orderflow-workflow.json"
  docker exec "$c" n8n import:workflow --input=/tmp/orderflow-workflow.json 2>&1 | grep -v 'license SDK' | sed 's/^/  import: /'
  # The old echo workflow listens on the same path; deactivate it so only one answers (ADR 060).
  docker exec "$c" n8n unpublish:workflow --id="$N8N_OLD_WF_ID" 2>&1 | grep -v 'license SDK' | sed 's/^/  retire-old: /' || true
  # The running n8n still holds the old webhook registration, which makes publishing the new workflow
  # fail with "conflict with one of the webhooks". Restart first so the path is free.
  (cd "$BASE" && docker compose restart n8n) >/dev/null
  sleep 25
  # publish:workflow replaces the deprecated update:workflow --active=true.
  docker exec "$c" n8n publish:workflow --id="$N8N_WF_ID" 2>&1 | grep -v 'license SDK' | sed 's/^/  publish: /'
  docker exec -u root "$c" rm -f /tmp/orderflow-workflow.json || true
  # Activation by CLI only takes effect after a restart.
  cd "$BASE" && docker compose restart n8n
  sleep 25; echo "n8n health: $(code http://127.0.0.1:5678/healthz)"
  task_n8n_status
}

case "$TASK" in
  status) task_status ;;
  tunnel-route) task_tunnel_route ;;
  n8n-env) task_n8n_env ;;
  retire-old-frontend) task_retire_old_frontend ;;
  backend-logs) task_backend_logs ;;
  frontend-mode) task_frontend_mode ;;
  login-probe) task_login_probe ;;
  n8n-import) task_n8n_import ;;
  n8n-status) task_n8n_status ;;
  *) echo "unknown task: $TASK"; exit 2 ;;
esac
