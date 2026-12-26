#!/usr/bin/env bash
# Deploys one service image to this server, health-checks it, rolls back on failure.
#
# Run as root (CI runs it through AWS SSM Run Command, which executes as root). Usage:
#   GHCR_TOKEN=<token> deploy-service.sh <backend|frontend> <full-image-ref>
# GHCR_TOKEN (short-lived, from the CI run) is used for one `docker login`, then `docker logout`.
# Each service has its own directory under /opt/order-flow with a docker-compose.yml that CI copies
# there, plus current_image / previous_image files that this script maintains.
set -euo pipefail

SERVICE="${1:?usage: deploy-service.sh <backend|frontend> <image-ref>}"
IMAGE="${2:?usage: deploy-service.sh <backend|frontend> <image-ref>}"
BASE=/opt/order-flow
LOG="$BASE/deploys.log"
WAIT_SECONDS=60
case "$SERVICE" in
  backend)  DIR="$BASE/backend";  HEALTH_URL=http://127.0.0.1:8080/health; ENV_FILE="$BASE/backend.env"; IMAGE_VAR=BACKEND_IMAGE ;;
  frontend) DIR="$BASE/frontend"; HEALTH_URL=http://127.0.0.1:3000/;       ENV_FILE="";                IMAGE_VAR=FRONTEND_IMAGE ;;
  *) echo "unknown service: $SERVICE"; exit 2 ;;
esac
COMPOSE=(docker compose -p "order-flow-$SERVICE" -f "$DIR/docker-compose.yml")

log() { printf '%s %s\n' "$(date -u +%FT%TZ)" "$*" | tee -a "$LOG"; }

mkdir -p "$DIR"
exec 9>"$DIR/.deploy.lock"
flock -n 9 || { echo "another $SERVICE deploy is running"; exit 1; }

# Preflight (not rollback cases).
[ -z "$ENV_FILE" ] || [ -f "$ENV_FILE" ] || { echo "missing $ENV_FILE: run the Configure server env workflow first"; exit 2; }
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

up() {
  env "$IMAGE_VAR=$1" ${ENV_FILE:+BACKEND_ENV_FILE=$ENV_FILE} "${COMPOSE[@]}" up -d --no-build --remove-orphans
}

# Pull (login only for the duration of the pull).
if [ -n "${GHCR_TOKEN:-}" ]; then
  printf '%s' "$GHCR_TOKEN" | docker login ghcr.io -u ci --password-stdin >/dev/null
  trap 'docker logout ghcr.io >/dev/null 2>&1 || true' EXIT
fi
unset GHCR_TOKEN
docker pull "$IMAGE" >/dev/null
docker logout ghcr.io >/dev/null 2>&1 || true

log "deploy start service=$SERVICE image=$IMAGE previous=${PREVIOUS:-none}"
up "$IMAGE"

if healthy; then
  [ -n "$PREVIOUS" ] && [ "$PREVIOUS" != "$IMAGE" ] && echo "$PREVIOUS" > "$DIR/previous_image"
  echo "$IMAGE" > "$DIR/current_image"
  log "deploy ok service=$SERVICE image=$IMAGE"
  docker image prune -f >/dev/null 2>&1 || true
  exit 0
fi

log "deploy FAILED health check service=$SERVICE image=$IMAGE"
"${COMPOSE[@]}" logs --tail 40 "$SERVICE" 2>&1 | sed "s/^/  $SERVICE: /" || true
if [ -n "$PREVIOUS" ]; then
  log "rolling back $SERVICE to $PREVIOUS"
  up "$PREVIOUS"
  if healthy; then log "rollback ok service=$SERVICE image=$PREVIOUS"; else log "ROLLBACK ALSO UNHEALTHY service=$SERVICE, needs a human"; fi
else
  log "no previous image to roll back to; stopping the failed $SERVICE container"
  "${COMPOSE[@]}" down || true
fi
exit 1
