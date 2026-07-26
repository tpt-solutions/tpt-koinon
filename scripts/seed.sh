#!/usr/bin/env bash
# Seed the Go API server with sample data so the dashboard shows real entities.
# Usage: ./scripts/seed.sh [API_BASE]
#   API_BASE defaults to http://localhost:8080

set -euo pipefail

API="${1:-http://localhost:8080}"

post() {
  local path="$1"
  local data="$2"
  curl -s -X POST "$API$path" \
    -H "Content-Type: application/json" \
    -d "$data"
}

echo "Seeding $API ..."

# ── Create accounts ─────────────────────────────────────────────────
echo "Creating accounts..."
PRINCIPAL=$(post /accounts '{}' | python3 -c "import sys,json; print(json.load(sys.stdin)['id'])" 2>/dev/null \
  || post /accounts '{}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "  Principal: $PRINCIPAL"

AGENT_A=$(post /accounts '{}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "  Agent A:   $AGENT_A"

AGENT_B=$(post /accounts '{}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "  Agent B:   $AGENT_B"

PROVIDER=$(post /accounts '{}' | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "  Provider:  $PROVIDER"

# ── Fund accounts ───────────────────────────────────────────────────
echo "Funding accounts..."
post /accounts/fund "{\"account_id\":\"$PRINCIPAL\",\"amount\":5000000}" > /dev/null
post /accounts/fund "{\"account_id\":\"$AGENT_A\",\"amount\":1000000}" > /dev/null
post /accounts/fund "{\"account_id\":\"$AGENT_B\",\"amount\":500000}" > /dev/null
post /accounts/fund "{\"account_id\":\"$PROVIDER\",\"amount\":2000000}" > /dev/null
echo "  Funded principal=5.00, agent_a=1.00, agent_b=0.50, provider=2.00"

# ── Issue mandates ──────────────────────────────────────────────────
echo "Issuing mandates..."
post /mandates "{\"principal_id\":\"$PRINCIPAL\",\"agent_id\":\"$AGENT_A\",\"max_spend\":2000000}" > /dev/null
echo "  Mandate: principal -> agent_a (limit 2.00)"
post /mandates "{\"principal_id\":\"$PRINCIPAL\",\"agent_id\":\"$AGENT_B\",\"max_spend\":500000}" > /dev/null
echo "  Mandate: principal -> agent_b (limit 0.50)"

# ── Transfer between agents ────────────────────────────────────────
echo "Creating transfers..."
post /transfers "{\"from_account\":\"$AGENT_A\",\"to_account\":\"$AGENT_B\",\"amount\":100000}" > /dev/null
echo "  Transfer: agent_a -> agent_b = 0.10"
post /transfers "{\"from_account\":\"$PRINCIPAL\",\"to_account\":\"$PROVIDER\",\"amount\":250000}" > /dev/null
echo "  Transfer: principal -> provider = 0.25"

# ── Create escrow ──────────────────────────────────────────────────
echo "Creating escrow..."
post /escrows "{\"buyer_id\":\"$AGENT_A\",\"seller_id\":\"$PROVIDER\",\"price\":300000,\"platform_fee\":15000}" > /dev/null
echo "  Escrow: agent_a -> provider = 0.30 (fee 0.015)"

# ── Create streaming payment ───────────────────────────────────────
echo "Creating streaming payment..."
post /streams "{\"payer_id\":\"$PRINCIPAL\",\"payee_id\":\"$PROVIDER\",\"rate_per_second\":1000,\"max_total\":50000}" > /dev/null
echo "  Stream: principal -> provider @ 0.001/s, max 0.05"

# ── Create RFP and proposal ────────────────────────────────────────
echo "Creating RFP and proposal..."
RFP=$(post /rfps "{\"requester_id\":\"$AGENT_A\",\"description\":\"GPU compute for model inference\",\"category\":\"compute\",\"max_budget\":1000000}" \
  | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
echo "  RFP: $RFP"

post /proposals "{\"rfp_id\":\"$RFP\",\"provider_id\":\"$PROVIDER\",\"price\":750000,\"description\":\"A100 GPU cluster, 99.9% uptime SLA\"}" > /dev/null
echo "  Proposal: provider responds with 0.75"

# ── Create negotiation ─────────────────────────────────────────────
echo "Creating negotiation..."
post /negotiations "{\"buyer_id\":\"$AGENT_B\",\"seller_id\":\"$PROVIDER\",\"service\":\"LLM inference API\"}" > /dev/null
echo "  Negotiation: agent_b <-> provider for LLM inference"

# ── Assert agent capabilities (knowledge base) ─────────────────────
echo "Asserting agent capabilities..."
post /facts "{\"subject\":\"$PROVIDER\",\"predicate\":\"capability\",\"object\":\"llm_inference\",\"confidence\":0.95}" > /dev/null
post /facts "{\"subject\":\"$PROVIDER\",\"predicate\":\"capability\",\"object\":\"gpu_compute\",\"confidence\":0.98}" > /dev/null
post /facts "{\"subject\":\"$AGENT_A\",\"predicate\":\"specialization\",\"object\":\"data_analysis\",\"confidence\":0.90}" > /dev/null
post /facts "{\"subject\":\"$AGENT_B\",\"predicate\":\"specialization\",\"object\":\"nlp\",\"confidence\":0.85}" > /dev/null
echo "  Registered 4 agent capability facts"

# ── Rate provider ──────────────────────────────────────────────────
echo "Rating provider..."
post /reputation/rate "{\"provider_id\":\"$PROVIDER\",\"rating\":5}" > /dev/null
post /reputation/rate "{\"provider_id\":\"$PROVIDER\",\"rating\":4}" > /dev/null
echo "  Provider rated: 5, 4"

# ── Fiat on-ramp ──────────────────────────────────────────────────
echo "Fiat on-ramp..."
post /fiat/on-ramp "{\"account_id\":\"$PRINCIPAL\",\"amount\":10000000,\"reference\":\"BANK-TRANSFER-001\"}" > /dev/null
echo "  Fiat deposit: 10.00 to principal"

echo ""
echo "Seed complete. Dashboard at http://localhost:3000 should now show real data."
