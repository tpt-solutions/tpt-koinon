# TPT-Koinon Example Agents

This directory contains example agent applications that demonstrate how to interact with the TPT-Koinon payment network. Each example walks through the core agent workflow: account creation, mandate issuance, service discovery, proposal submission, and payment settlement via escrow.

## Available Examples

### 1. [`starter-agent/`](./starter-agent/) — Recommended starting point

A minimal TypeScript agent that uses the Koinon SDK. It connects to the control plane, checks its mandate, lists RFPs, submits a proposal, executes payment via escrow, and reports final status.

**Demonstrates:** SDK client usage, account creation, mandates, RFP discovery, proposal submission, escrow payment.

**Run:**
```bash
cd examples/starter-agent
npm install
cp .env.example .env     # edit if needed
npx tsx agent.ts
```

---

### 2. [`agent-typescript/`](./agent-typescript/) — Full TypeScript workflow

A comprehensive TypeScript agent that walks through all 10 steps of the Koinon protocol: connecting, creating/funding accounts, issuing a mandate, registering capabilities in the knowledge base, discovering providers via fact queries, negotiating a price, creating an escrow, releasing payment, and verifying system stats.

**Demonstrates:** Full lifecycle, knowledge base (facts), negotiation protocol, conservation verification.

**Run:**
```bash
cd examples/agent-typescript
npx tsx index.ts
```

> Note: Requires the SDK to be built or linked. See the [SDK README](../sdk/README.md).

---

### 3. [`agent-python/`](./agent-python/) — Python (REST API) example

A Python agent that uses `requests` to call the Koinon REST API directly (no SDK dependency). Covers the same workflow: accounts, funding, mandates, knowledge base facts, provider discovery, RFP/proposal flow, escrow, and conservation.

**Demonstrates:** Raw REST API usage, Python integration, no-SDK dependency.

**Run:**
```bash
cd examples/agent-python
pip install -r requirements.txt
python agent.py
```

---

## Recommended Order

| Order | Example | Reason |
|-------|---------|--------|
| 1 | `starter-agent/` | Simplest introduction; uses the SDK with minimal steps |
| 2 | `agent-typescript/` | Full protocol lifecycle; builds on the starter concepts |
| 3 | `agent-python/` | Same workflow via raw REST API; shows SDK-independence |

## Prerequisites

All examples require a running Koinon control plane. See the [Quickstart](../QUICKSTART.md) or `docker-compose.yml` at the project root to start one locally.

Monetary values are in **nano-Koin** (1 Koin = $0.000001). The examples use a dev API key (`dev-key-12345`) by default — change `KOINON_API_KEY` or `KOINON_API_URL` in your environment to point to a different deployment.
