#!/usr/bin/env bash
# Deploys one backend image to this server, health-checks it, rolls back on failure.
#
# Run as root (the CI job copies it over and runs it with sudo). Usage:
#   deploy-backend.sh <full-image-ref>          e.g. ghcr.io/owner/order-flow-backend:<sha>
# Line 1 of stdin may carry "GHCR_TOKEN=<token>" (short-lived, from the CI run);
# it is used for one `docker login`, then `docker logout`. It is never written to disk by us.
set -euo pipefail

IMAGE="${1:?usage: deploy-backend.sh <image-ref>}"
DIR=/opt/order-flow/backend
ENV_FILE=/opt/order-flow/backend.env
LOG=/opt/order-flow/deploys.log
HEALTH_URL=http://127.0.0.1:8080/health
WAIT_SECONDS=60
COMPOSE=(docker compose -p order-flow-backend -f "$DIR/docker-compose.yml")

log() { printf '%s %s\n' "$(date -u +%FT%TZ)" "$*" | tee -a "$LOG"; }

mkdir -p "$DIR"
exec 9>"$DIR/.deploy.lock"
flock -n 9 || { echo "another deploy is running"; exit 1; }

# Preflight: the secrets file is created by hand once (see docs/cicd.md). Not a rollback case.
[ -f "$ENV_FILE" ] || { echo "missing $ENV_FILE: do the one-time server setup first"; exit 2; }
[ -f "$DIR/docker-compose.yml" ] || { echo "missing $DIR/docker-compose.yml: CI copies it before running this"; exit 2; }

PREVIOUS="$(cat "$DIR/current_image" 2>/dev/null || true)"

healthy() {
  local i
  for ((i = 0; i < WAIT_SECONDS; i += 2)); do
    curl -fsS --max-time 3 "$HEALTH_URL" >/dev/null 2>&1 && return 0
    sleep 2
  done
  return 1
}

up() { BACKEND_IMAGE="$1" BACKEND_ENV_FILE="$ENV_FILE" "${COMPOSE[@]}" up -d --no-build --remove-orphans; }

# Pull (login only for the duration of the pull).
if IFS= read -r -t 2 first_line && [[ "$first_line" == GHCR_TOKEN=* ]]; then
  printf '%s' "${first_line#GHCR_TOKEN=}" | docker login ghcr.io -u ci --password-stdin >/dev/null
  trap 'docker logout ghcr.io >/dev/null 2>&1 || true' EXIT
fi
docker pull "$IMAGE" >/dev/null
docker logout ghcr.io >/dev/null 2>&1 || true

log "deploy start image=$IMAGE previous=${PREVIOUS:-none}"
up "$IMAGE"

if healthy; then
  [ -n "$PREVIOUS" ] && [ "$PREVIOUS" != "$IMAGE" ] && echo "$PREVIOUS" > "$DIR/previous_image"
  echo "$IMAGE" > "$DIR/current_image"
  log "deploy ok image=$IMAGE"
  # Keep the new and previous images, drop other old ones.
  docker image prune -f >/dev/null 2>&1 || true
  exit 0
fi

log "deploy FAILED health check image=$IMAGE"
"${COMPOSE[@]}" logs --tail 40 backend 2>&1 | sed 's/^/  backend: /' || true
if [ -n "$PREVIOUS" ]; then
  log "rolling back to $PREVIOUS"
  up "$PREVIOUS"
  if healthy; then log "rollback ok image=$PREVIOUS"; else log "ROLLBACK ALSO UNHEALTHY, needs a human"; fi
else
  log "no previous image to roll back to; stopping the failed container"
  "${COMPOSE[@]}" down || true
fi
exit 1
