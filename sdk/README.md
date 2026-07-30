# @tpt-solutions/koinon-sdk

TypeScript client for the [tpt-koinon](https://github.com/tpt-solutions/tpt-koinon) payments protocol — a formally verified, sub-second settlement layer for autonomous AI agent transactions.

## Installation

```bash
npm install @tpt-solutions/koinon-sdk
```

## Quick Start

```ts
import { KoinonClient } from "@tpt-solutions/koinon-sdk";

const client = new KoinonClient("http://localhost:8080", "dev-key-12345");

// Create and fund an account (amounts in nano-Koin; 1 Koin = $0.000001)
const alice = await client.createAccount();
await client.fundAccount(alice.id, 1_000_000);

// Create a second account and transfer
const bob = await client.createAccount();
const tx = await client.transfer(alice.id, bob.id, 50_000);
console.log("Transfer complete:", tx.transaction_id);
```

## Configuration

| Option | Default | Description |
|--------|---------|-------------|
| `baseUrl` | `http://localhost:8080` | Control plane API endpoint |
| `apiKey` | — | `X-API-Key` header value |

```ts
// Local dev with API key
const client = new KoinonClient("http://localhost:8080", "dev-key-12345");

// Production
const client = new KoinonClient("https://api.tpt-solutions.com", process.env.KOINON_API_KEY);
```

## API Overview

### Account Operations

| Method | Description |
|--------|-------------|
| `createAccount()` | Create a new account |
| `listAccounts()` | List all accounts |
| `getBalance(accountId)` | Get account balance |
| `fundAccount(accountId, amount)` | Add funds to an account |

### Transfers

| Method | Description |
|--------|-------------|
| `transfer(from, to, amount)` | Transfer nano-Koin between accounts |
| `listTransactions()` | List all transactions |

### Mandates

| Method | Description |
|--------|-------------|
| `issueMandate(principalId, agentId, maxSpend)` | Grant spending authority to an agent |
| `listMandates()` | List all mandates |
| `revokeMandate(mandateId)` | Revoke a mandate |

### Escrow

| Method | Description |
|--------|-------------|
| `createEscrow(buyerId, sellerId, price, fee)` | Create an escrow with platform fee |
| `releaseEscrow(escrowId)` | Release funds to seller |
| `refundEscrow(escrowId)` | Refund funds to buyer |
| `listEscrows()` | List all escrows |

### Streaming Payments

| Method | Description |
|--------|-------------|
| `createStream(payerId, payeeId, ratePerSecond, maxTotal)` | Start a payment stream |
| `checkpointStream(streamId)` | Settle streamed amount so far |
| `listStreams()` | List all streams |

### RFP & Proposals

| Method | Description |
|--------|-------------|
| `createRFP(requesterId, description, category, maxBudget)` | Post a request for proposals |
| `closeRFP(rfpId)` | Close an open RFP |
| `listRFPs()` | List all RFPs |
| `submitProposal(rfpId, providerId, price, description)` | Respond to an RFP |
| `listProposals()` | List all proposals |

### Negotiations

| Method | Description |
|--------|-------------|
| `createNegotiation(buyerId, sellerId, service)` | Start a negotiation |
| `concludeNegotiation(negotiationId, outcome, agreedPrice?)` | Conclude a negotiation |
| `listNegotiations()` | List all negotiations |

### Reputation

| Method | Description |
|--------|-------------|
| `getReputation(providerId)` | Get a provider's reputation score |
| `rateProvider(providerId, rating)` | Rate a provider |
| `listReputations()` | List all reputation scores |

### Knowledge Base (tpt-eve)

| Method | Description |
|--------|-------------|
| `assertFact(subject, predicate, object, confidence?)` | Assert a knowledge fact |
| `queryFacts(subject?, predicate?)` | Query facts with optional filters |

### Fiat Bridge

| Method | Description |
|--------|-------------|
| `fiatOnRamp(accountId, amount, reference)` | Deposit fiat into an account |
| `fiatOffRamp(accountId, amount, reference)` | Withdraw fiat from an account |
| `listFiatTransactions(accountId?)` | List fiat bridge transactions |

### Webhooks

| Method | Description |
|--------|-------------|
| `createWebhook(url, events)` | Register a webhook |
| `listWebhooks()` | List registered webhooks |
| `deleteWebhook(webhookId)` | Remove a webhook |

### Policy Simulation

| Method | Description |
|--------|-------------|
| `simulateTransfer(mandateId, amount)` | Check whether a transfer would be authorized |

### Transparency

| Method | Description |
|--------|-------------|
| `getMandateSpendHistory(mandateId)` | Get all transactions under a mandate |
| `getAccountTransparency(accountId)` | Get all transactions for an account |

### Analytics

| Method | Description |
|--------|-------------|
| `getSpendAnalytics()` | Account-level spend analysis and anomaly detection |

### System

| Method | Description |
|--------|-------------|
| `getStats()` | Global system statistics |

## Types

The SDK exports TypeScript interfaces for all entities: `Account`, `Mandate`, `Transaction`, `Escrow`, `StreamingPayment`, `RFP`, `Proposal`, `Negotiation`, `Reputation`, `AgentFact`, `FiatTransaction`, `Webhook`, `WebhookEvent`, `SpendAnalyticsResponse`, `Stats`, and `PaginatedResponse<T>`.

## Examples

- [Starter Agent](https://github.com/tpt-solutions/tpt-koinon/tree/main/examples/starter-agent) — full agent workflow with mandate, RFP, proposal, and escrow
- [TypeScript Agent](https://github.com/tpt-solutions/tpt-koinon/tree/main/examples/agent-typescript) — minimal agent example
- [Python Agent](https://github.com/tpt-solutions/tpt-koinon/tree/main/examples/agent-python) — equivalent agent in Python

## License

MIT OR Apache-2.0
