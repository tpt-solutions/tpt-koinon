#!/usr/bin/env python3
"""
TPT-Koinon Python Example Agent

Demonstrates the full agent workflow using the raw REST API:
  1. Create accounts and fund them
  2. Issue a mandate from a human principal
  3. Register capabilities in the knowledge base
  4. Discover service providers via fact queries
  5. Create an RFP and submit a proposal
  6. Execute payment via escrow
  7. Verify conservation

Run: python agent.py
"""

import os
import requests
import json

API_BASE = os.environ.get("KOINON_API_URL", "http://localhost:8080")
API_KEY = os.environ.get("KOINON_API_KEY", "dev-key-12345")

HEADERS = {
    "Content-Type": "application/json",
    "X-API-Key": API_KEY,
}


def post(path, data=None):
    """POST to the API and return JSON."""
    url = f"{API_BASE}{path}"
    resp = requests.post(url, headers=HEADERS, json=data)
    resp.raise_for_status()
    return resp.json()


def get(path):
    """GET from the API and return JSON."""
    url = f"{API_BASE}{path}"
    resp = requests.get(url, headers=HEADERS)
    resp.raise_for_status()
    return resp.json()


def main():
    # ── Step 1: Health check ────────────────────────────────────────
    print("=== Step 1: Health check ===")
    health = requests.get(f"{API_BASE}/health").json()
    print(f"  Status: {health['status']}")

    # ── Step 2: Create accounts ─────────────────────────────────────
    print("\n=== Step 2: Creating accounts ===")

    principal = post("/accounts")
    print(f"  Principal (human): {principal['id']}")

    agent = post("/accounts")
    print(f"  Agent (AI):        {agent['id']}")

    provider = post("/accounts")
    print(f"  Provider:          {provider['id']}")

    # ── Step 3: Fund accounts ───────────────────────────────────────
    print("\n=== Step 3: Funding accounts ===")

    post("/accounts/fund", {"account_id": principal["id"], "amount": 5_000_000})
    print(f"  Funded principal:  5,000,000 nano-Koin ($5.00)")

    post("/accounts/fund", {"account_id": provider["id"], "amount": 2_000_000})
    print(f"  Funded provider:   2,000,000 nano-Koin ($2.00)")

    # ── Step 4: Issue a mandate ─────────────────────────────────────
    print("\n=== Step 4: Issuing mandate ===")

    mandate = post("/mandates", {
        "principal_id": principal["id"],
        "agent_id": agent["id"],
        "max_spend": 1_000_000,
    })
    print(f"  Mandate: {mandate['id']}")
    print(f"  Principal -> Agent: max {mandate['max_spend']} nano-Koin")
    print(f"  Status: {mandate['status']}")

    # ── Step 5: Register capabilities ───────────────────────────────
    print("\n=== Step 5: Registering capabilities ===")

    post("/facts/assert", {
        "subject": provider["id"],
        "predicate": "capability",
        "object": "llm_inference",
        "confidence": 0.95,
    })
    post("/facts/assert", {
        "subject": provider["id"],
        "predicate": "capability",
        "object": "gpu_compute",
        "confidence": 0.98,
    })
    print("  Provider capabilities registered")

    # ── Step 6: Discover providers ──────────────────────────────────
    print("\n=== Step 6: Discovering providers ===")

    facts = get("/facts?predicate=capability")
    print(f"  Found {len(facts['data'])} capability facts:")
    for fact in facts["data"]:
        print(f"    {fact['subject'][:8]}... {fact['predicate']} {fact['object']} "
              f"(confidence: {fact['confidence']})")

    # ── Step 7: Create RFP and submit proposal ──────────────────────
    print("\n=== Step 7: Creating RFP and submitting proposal ===")

    rfp = post("/rfps", {
        "requester_id": agent["id"],
        "description": "GPU compute for model inference",
        "category": "compute",
        "max_budget": 1_000_000,
    })
    print(f"  RFP created: {rfp['id']}")

    proposal = post("/proposals", {
        "rfp_id": rfp["id"],
        "provider_id": provider["id"],
        "price": 750_000,
        "description": "A100 GPU cluster, 99.9% uptime SLA",
    })
    print(f"  Proposal submitted: {proposal['id']} at 750,000 nano-Koin")

    # ── Step 8: Create escrow ───────────────────────────────────────
    print("\n=== Step 8: Creating escrow ===")

    escrow = post("/escrows", {
        "buyer_id": agent["id"],
        "seller_id": provider["id"],
        "price": 500_000,
        "platform_fee": 25_000,
    })
    print(f"  Escrow created: {escrow['id']}")
    print(f"  Price: {escrow['price']} nano-Koin")
    print(f"  Fee:   {escrow['platform_fee']} nano-Koin")
    print(f"  State: {escrow['state']}")

    # ── Step 9: Release escrow ──────────────────────────────────────
    print("\n=== Step 9: Releasing escrow ===")

    released = post(f"/escrows/release?escrow_id={escrow['id']}")
    print(f"  Escrow state: {released['state']}")

    agent_bal = get(f"/accounts/balance?account_id={agent['id']}")
    provider_bal = get(f"/accounts/balance?account_id={provider['id']}")
    print(f"  Agent balance:    {agent_bal['balance']} nano-Koin")
    print(f"  Provider balance: {provider_bal['balance']} nano-Koin")

    # ── Step 10: System stats ───────────────────────────────────────
    print("\n=== Step 10: System stats ===")

    stats = get("/stats")
    for key, value in stats.items():
        print(f"  {key}: {value}")

    print("\n=== Agent workflow complete ===")


if __name__ == "__main__":
    main()
