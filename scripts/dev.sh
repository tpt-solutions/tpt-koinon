#!/usr/bin/env bash
# One-command development startup for tpt-koinon.
# Builds the Rust workspace, starts the Go API server and the dashboard dev server,
# then prints the local URLs.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
API_PORT="${API_PORT:-8080}"
DASHBOARD_PORT="${DASHBOARD_PORT:-3000}"

cleanup() {
  echo ""
  echo "Shutting down..."
  if [ -n "${API_PID:-}" ]; then
    kill "$API_PID" 2>/dev/null || true
    wait "$API_PID" 2>/dev/null || true
  fi
  if [ -n "${DASH_PID:-}" ]; then
    kill "$DASH_PID" 2>/dev/null || true
    wait "$DASH_PID" 2>/dev/null || true
  fi
  echo "Stopped."
}
trap cleanup EXIT INT TERM

# ── Build Rust workspace ────────────────────────────────────────────
echo "Building Rust workspace..."
cargo build --workspace

# ── Build Go control-plane ──────────────────────────────────────────
echo "Building Go control-plane..."
(cd "$ROOT/control-plane" && go build -o api .)

# ── Start Go API server ─────────────────────────────────────────────
echo "Starting Go API server on port $API_PORT..."
(cd "$ROOT/control-plane" && ./api) &
API_PID=$!
sleep 1

if ! kill -0 "$API_PID" 2>/dev/null; then
  echo "ERROR: Go API server failed to start."
  exit 1
fi

# ── Install dashboard dependencies ──────────────────────────────────
echo "Installing dashboard dependencies..."
(cd "$ROOT/dashboard" && npm install --silent)

# ── Start dashboard dev server ──────────────────────────────────────
echo "Starting dashboard dev server on port $DASHBOARD_PORT..."
(cd "$ROOT/dashboard" && npx vite --port "$DASHBOARD_PORT") &
DASH_PID=$!
sleep 2

echo ""
echo "╔══════════════════════════════════════════╗"
echo "║        tpt-koinon dev environment        ║"
echo "╠══════════════════════════════════════════╣"
echo "║  Go API:      http://localhost:$API_PORT     ║"
echo "║  Dashboard:   http://localhost:$DASHBOARD_PORT  ║"
echo "║  Health:      http://localhost:$API_PORT/health ║"
echo "╚══════════════════════════════════════════╝"
echo ""
echo "Press Ctrl+C to stop all servers."

wait
