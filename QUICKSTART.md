# TPT-Koinon Quickstart

Get up and running in 5 minutes.

## Prerequisites

- **Rust** 1.97+ (`rustup`)
- **Go** 1.26+
- **Node.js** 22+
- **Docker** (optional, for containerized setup)

## 1. Clone and build

```bash
git clone https://github.com/tpt-solutions/tpt-koinon.git
cd tpt-koinon
cargo build --workspace
```

## 2. Start the dev server

**macOS / Linux (bash):**
```bash
./scripts/dev.sh
```

**Windows (PowerShell):**
```powershell
.\scripts\dev.ps1
```

**Or run manually in 2 terminals:**

Terminal 1 — Go API:
```bash
cd control-plane && go run ./cmd/api
```

Terminal 2 — Dashboard:
```bash
cd dashboard && npm run dev
```

This starts the Go API on `http://localhost:8080` and the dashboard on `http://localhost:3000`.

## 3. Seed demo data

In a second terminal:

```bash
./scripts/seed.sh
```

## 4. Open the dashboard

Visit **http://localhost:3000** to see accounts, transactions, escrows, RFPs, and more.

All API requests require the `X-API-Key` header. The default dev key is `dev-key-12345`.

## 5. Try the CLI demo

```bash
cargo run -p koinon-cli -- demo
```

This runs a complete end-to-end agent workflow: create accounts, fund them, issue a mandate, negotiate, settle, and verify conservation.

## 6. Manual workflow via CLI

```bash
cargo run -p koinon-cli -- create-account
# Output: Account <ID> created

# Fund it
cargo run -p koinon-cli -- fund --account <ID> --amount 10.00

# Transfer to another account
cargo run -p koinon-cli -- transfer --from <ID_A> --to <ID_B> --amount 2.50

# Check balance
cargo run -p koinon-cli -- balance --account <ID>
```

## 7. Try the SDK from Node.js

```bash
node --input-type=module << 'EOF'
import { KoinonClient } from "./sdk/src/index.ts";

const client = new KoinonClient("http://localhost:8080", "dev-key-12345");

const acct = await client.createAccount();
console.log("Created:", acct.id);

const funded = await client.fundAccount(acct.id, 500_000);
console.log("Balance:", funded.balance, "nano-Koin");
EOF
```

## 8. Try the examples

```bash
cd examples/agent-typescript && npx tsx index.ts
cd examples/agent-python && pip install -r requirements.txt && python agent.py
```

## 9. Try the starter agent

```bash
cd examples/starter-agent && npm install && npx tsx agent.ts
```

## Docker Compose (full stack)

```bash
docker compose up --build
```

Starts the Go API, dashboard, and PostgreSQL. Dashboard at http://localhost:3000.

## API health check

```bash
curl http://localhost:8080/health
# {"status":"ok"}
```

## API key

All endpoints except `/health` require an `X-API-Key` header. Default dev key:

```
dev-key-12345
```

## Pagination

All list endpoints support pagination:

```
GET /accounts?limit=10&offset=0
GET /transactions?limit=20&offset=10
```

Default: 50 items, max: 200. Responses wrap results in:

```json
{
  "data": [...],
  "total": 150,
  "limit": 50,
  "offset": 0
}
```

## Filtering

List endpoints support resource-specific filters:

| Endpoint | Filters |
|----------|---------|
| `GET /accounts` | `min_balance` |
| `GET /mandates` | `agent_id`, `status` |
| `GET /escrows` | `buyer_id`, `seller_id`, `state` |
| `GET /streams` | `payer_id`, `payee_id`, `state` |
| `GET /rfps` | `requester_id`, `status`, `category` |
| `GET /proposals` | `rfp_id`, `provider_id`, `status` |
| `GET /negotiations` | `buyer_id`, `seller_id`, `outcome` |
| `GET /transactions` | `from_account`, `to_account`, `kind` |
| `GET /facts` | `subject`, `predicate` |
| `GET /fiat/transactions` | `account_id` |

## Idempotency

POST endpoints support the `Idempotency-Key` header for safe retries:

```bash
curl -X POST http://localhost:8080/transfers \
  -H "X-API-Key: dev-key-12345" \
  -H "Idempotency-Key: my-unique-key-123" \
  -H "Content-Type: application/json" \
  -d '{"from_account":"...","to_account":"...","amount":1000}'
```

## Webhooks

Register a webhook to get notified of events:

```bash
curl -X POST http://localhost:8080/webhooks \
  -H "X-API-Key: dev-key-12345" \
  -H "Content-Type: application/json" \
  -d '{"url":"https://your-server.com/hook","events":["escrow.released"]}'
```

## Policy simulation

Check if a transfer would be authorized without executing it:

```bash
curl -X POST http://localhost:8080/simulate/transfer \
  -H "X-API-Key: dev-key-12345" \
  -H "Content-Type: application/json" \
  -d '{"mandate_id":"...","amount":50000}'
# {"authorized":true,"reason":""}
```

## OpenAPI spec

Full API documentation is at `control-plane/openapi.yaml`. Render with:

```bash
npx @redocly/cli build-docs control-plane/openapi.yaml -o api-docs.html
```
