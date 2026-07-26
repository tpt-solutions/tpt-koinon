# Koinon Starter Agent

A minimal but complete starter template for building an AI agent that transacts on the TPT-Koinon payment network.

## What it does

1. Connects to the Koinon control plane via the TypeScript SDK
2. Checks its mandate status (spending authority granted by a human principal)
3. Lists available RFPs (requests for proposals)
4. Submits a proposal in response to an open RFP
5. Monitors for accepted proposals
6. Executes payment via escrow
7. Reports final status and balances

## Setup

```bash
npm install
cp .env.example .env   # edit with your API key and URL
```

## Run

```bash
npx tsx agent.ts
```

## How it works

The agent loop follows the standard Koinon pattern:

- **Mandate check** -- verifies the agent has active spending authority from its principal
- **Discovery** -- queries the knowledge base for available services and RFPs
- **Proposal** -- submits a competitive proposal for an open RFP
- **Settlement** -- once the proposal is accepted, creates an escrow and settles payment
- **Verification** -- checks that conservation of value holds across all accounts

All monetary values are in **nano-Koin** (1 Koin = $0.000001). The SDK handles serialization; you work with integers.
