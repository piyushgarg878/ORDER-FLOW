#!/usr/bin/env bash
# Fills /opt/order-flow/backend.env (and the shared HMAC secret in .env) without ever printing a value.
# Run as root through SSM by .github/workflows/configure-server.yml. Rules:
#   - TOKEN_ENC_KEY and N8N_HMAC_SECRET are generated ONLY if missing; never overwritten (losing the
#     first one would make every seller re-enter their bot token).
#   - ORDERFLOW_HMAC_SECRET in .env is kept equal to N8N_HMAC_SECRET (n8n signs with the same value).
#   - Plain settings arrive as environment variables and are (re)written.
#   - DATABASE_URL, if SECRET_PARAM is set, is read from an SSM SecureString (instance role) and written.
#   - Files stay mode 600 and keep their current owner. Output names only, never values.
set -euo pipefail

BASE=/opt/order-flow
BACKEND="$BASE/backend.env"
SHARED="$BASE/.env"
[ -f "$SHARED" ] || { echo "missing $SHARED: is this the right server?"; exit 2; }
[ -f "$BACKEND" ] || { install -m 600 /dev/null "$BACKEND"; chown --reference="$SHARED" "$BACKEND"; }

has() { grep -q "^$1=." "$2"; }
store() {  # store NAME VALUE FILE
  local name="$1" value="$2" file="$3" tmp
  [ -n "$value" ] || { echo "refusing to write empty $name"; exit 1; }
  umask 077
  tmp="$(mktemp "${file}.XXXX")"
  { grep -v "^${name}=" "$file" 2>/dev/null || true; } > "$tmp"
  printf '%s=%s\n' "$name" "$value" >> "$tmp"
  chmod 600 "$tmp"; chown --reference="$file" "$tmp"; mv "$tmp" "$file"
}
value_of() { grep -m1 "^$1=" "$2" | cut -d= -f2-; }

# 1. Generated secrets, only when missing.
if has TOKEN_ENC_KEY "$BACKEND"; then echo "TOKEN_ENC_KEY: kept"; else store TOKEN_ENC_KEY "$(openssl rand -base64 32)" "$BACKEND"; echo "TOKEN_ENC_KEY: generated (back it up off the server)"; fi
if has N8N_HMAC_SECRET "$BACKEND"; then echo "N8N_HMAC_SECRET: kept"; else store N8N_HMAC_SECRET "$(openssl rand -hex 32)" "$BACKEND"; echo "N8N_HMAC_SECRET: generated"; fi
store ORDERFLOW_HMAC_SECRET "$(value_of N8N_HMAC_SECRET "$BACKEND")" "$SHARED"; echo "ORDERFLOW_HMAC_SECRET (.env): synced"

# 2. Plain settings.
for n in PUBLIC_BASE_URL N8N_WEBHOOK_URL ALLOWED_ORIGINS COOKIE_SECURE; do
  store "$n" "${!n:?$n not provided}" "$BACKEND"; echo "$n: set"
done

# 2b. Optional: AUTH_MODE (open = TEMPORARY any-credentials sign-in, ADR 043; password = normal).
if [ -n "${AUTH_MODE:-}" ]; then store AUTH_MODE "$AUTH_MODE" "$BACKEND"; echo "AUTH_MODE: $AUTH_MODE"; fi

# 3. DATABASE_URL from a short-lived SecureString, if provided.
if [ -n "${SECRET_PARAM:-}" ]; then
  val="$(aws ssm get-parameter --name "$SECRET_PARAM" --with-decryption --query Parameter.Value --output text --region "${AWS_REGION:?}")"
  store DATABASE_URL "$val"  "$BACKEND"; unset val; echo "DATABASE_URL: set"
elif has DATABASE_URL "$BACKEND"; then echo "DATABASE_URL: kept"
else echo "DATABASE_URL: MISSING (add the DATABASE_URL secret to the environment and run again)"; fi

# 3b. ORDER-INTAKE-ENGINE language model (ADR 066). All optional: without a key the engine is off and
# the rule-based parser handles orders. The API key comes from its own short-lived SecureString.
for n in INTAKE_PROVIDER INTAKE_MODEL; do
  if [ -n "${!n:-}" ]; then store "$n" "${!n}" "$BACKEND"; echo "$n: set"; fi
done
if [ -n "${INTAKE_SECRET_PARAM:-}" ]; then
  val="$(aws ssm get-parameter --name "$INTAKE_SECRET_PARAM" --with-decryption --query Parameter.Value --output text --region "${AWS_REGION:?}")"
  store INTAKE_API_KEY "$val" "$BACKEND"; unset val; echo "INTAKE_API_KEY: set"
elif has INTAKE_API_KEY "$BACKEND"; then echo "INTAKE_API_KEY: kept"
else echo "INTAKE_API_KEY: not set (engine off, rules only)"; fi

chmod 600 "$BACKEND" "$SHARED"

# 4. The container reads its env file only when it is created: recreate it so changes take effect.
img="$(cat "$BASE/backend/current_image" 2>/dev/null || true)"
if [ -n "$img" ] && [ -f "$BASE/backend/docker-compose.yml" ]; then
  BACKEND_IMAGE="$img" BACKEND_ENV_FILE="$BACKEND" docker compose -p order-flow-backend -f "$BASE/backend/docker-compose.yml" up -d --force-recreate --no-build >/dev/null
  echo "backend recreated to pick up the new settings"
fi
echo "backend.env keys: $(cut -d= -f1 "$BACKEND" | tr '\n' ' ')"
