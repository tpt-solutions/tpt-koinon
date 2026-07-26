# tpt-koinon — Full Platform Review

> Generated: 2026-07-25 | Scope: Every source file across Rust (8 crates), Go control-plane, TypeScript SDK/dashboard, CI, scripts, and Telos specs.

---

## Part 1: Bug Review

### 1.1 Critical — Fund Safety

| # | File | Issue | Severity | Status |
|---|------|-------|----------|--------|
| 1 | `control-plane/cmd/api/main.go:451` | `handleCreateEscrow` creates a throwaway platform account per escrow (`platform := uuid.New().String()`). Fees accumulate across unbounded ephemeral accounts, not a single treasury. Aggregating platform revenue is impossible. | High | **OPEN** |
| 2 | `control-plane/cmd/api/main.go:504` | `handleReleaseEscrow`: `platform.Balance -= esc.Price` then `plat.Balance += esc.Fee` — double-credits the platform (subtracts full price, then adds back fee, net: platform gains `esc.Fee` from nothing). The seller gets `esc.Price - esc.Fee`, but the total system balance increases by `esc.Fee` — **conservation violated**. | Critical | **OPEN** |
| 3 | `control-plane/cmd/api/main.go:517` | `handleReleaseEscrow` uses `nextTxNonce(s)` (global transaction index) instead of `nextNonce(platform)` (per-account nonce). This is inconsistent with `handleTransfer` which correctly uses per-account nonces. If nonce checking were ever enforced, this would break. | Medium | **OPEN** |
| 4 | `koinon-settlement/src/escrow.rs:84-86` | `seller_proceeds()` returns `self.price.checked_sub(self.platform_fee).unwrap_or(Koin::ZERO)` — on subtraction overflow (fee > price, which is already validated at construction but could happen via mutation), silently returns ZERO instead of an error. This is a defense-in-depth gap. | Low | **OPEN** |
| 5 | `koinon-ledger/src/dag.rs:86-93` | `balance_of` uses `checked_add(...).unwrap_or(inflow)` — if a single transaction overflows the accumulator, it silently clamps to the previous value rather than returning an error. For a payments ledger, this masks corruption. | Medium | **OPEN** |
| 6 | `koinon-settlement/src/stream.rs:112` | `checkpoint()`: `self.total_streamed.checked_add(amount).unwrap_or(self.max_total)` — overflow silently clamps to max. Combined with the auto-terminate check on line 116, this could terminate a stream prematurely if a single large accrual overflows. | Medium | **OPEN** |
| 7 | `koinon-persistence/src/lib.rs:255-256` | `get_balance` casts `i64` from Postgres to `Koin::from_raw(raw as i128)`. If the Postgres `NUMERIC` column stores a value > `i64::MAX`, the cast silently truncates. The schema uses `NUMERIC` (arbitrary precision) but the Rust code reads it as `i64`. | High | **OPEN** |
| 8 | `koinon-persistence/src/lib.rs:264,305,312,334` | Multiple `amount.raw() as i64` casts throughout `PersistentLedger` — any `Koin` value exceeding `i64::MAX` (9.2 quintillion nano-Koin = ~$9.2T) silently truncates. Not a near-term risk but violates the "arbitrary-precision" design goal. | Low | **OPEN** |
| 9 | `koinon-fiat/src/bridge.rs:87,123` | `on_ramp`/`off_ramp` pass `amount_koin as f64` to the provider. Converting `u64` to `f64` loses precision for values > 2^53 (~$9 quadrillion nano-Koin). The BaaSProvider trait interface uses `f64` for amounts — fundamentally unsuitable for a financial system. | Medium | **OPEN** |
| 10 | `control-plane/cmd/api/main.go:172-174` | `nextTxNonce(s)` derives nonce from `len(s.transactions) + 1` — a global counter, not per-account. This means two different accounts' transactions share a nonce namespace. If nonce validation were added to the Go API, concurrent transfers from different accounts could collide. | Medium | **OPEN** |

### 1.2 Security

| # | File | Issue | Severity | Status |
|---|------|-------|----------|--------|
| 11 | `control-plane/cmd/api/main.go:180` | `Access-Control-Allow-Origin: *` is hardcoded. In production this allows any website to make authenticated API calls. Should be configurable. | High | **OPEN** |
| 12 | `control-plane/cmd/api/main.go:141` | Default API key `dev-key-12345` is hardcoded and committed. No mechanism to rotate keys or use environment variables. | High | **OPEN** |
| 13 | `control-plane/cmd/api/main.go:203-222` | `withAPIKey` reads `s.apiKeys` under `RLock` but the key set is never modifiable after `NewStore()` — no endpoint to add/revoke keys at runtime. | Medium | **OPEN** |
| 14 | `sdk/src/index.ts:113-115` | SDK has no API key support. `KoinonClient` constructor only takes `baseUrl`. All SDK calls will fail against the authenticated Go API. | High | **OPEN** |
| 15 | `dashboard/src/api.ts:111-127` | Dashboard `ApiClient` sends no `X-API-Key` header. All dashboard calls will get 401 Unauthorized. | High | **OPEN** |
| 16 | `control-plane/cmd/api/main.go` | No rate limiting on any endpoint. An attacker can flood `/accounts/fund` to inflate balances, or `/reputation/rate` to manipulate trust scores. | Medium | **OPEN** |
| 17 | `koinon-core/src/mandate.rs:29` | `signature: Vec<u8>` is always empty (`vec![]`). Mandates are unsigned — any party can forge a mandate. The spec requires cryptographic signing via tpt-warden. | Critical | **OPEN** |
| 18 | `control-plane/cmd/api/main.go` | No input sanitization on string fields (description, category, service, reference). While not SQL-backed currently, these would be injection vectors if Postgres persistence is enabled. | Medium | **OPEN** |

### 1.3 Concurrency & Race Conditions

| # | File | Issue | Severity | Status |
|---|------|-------|----------|--------|
| 19 | `control-plane/cmd/api/main.go:451-476` | `handleCreateEscrow` acquires the lock, but the escrow creation + balance deduction + transaction recording are not atomic — if the process crashes between line 453 (buyer balance deduction) and line 464 (transaction append), the buyer loses funds with no escrow record. | High | **OPEN** |
| 20 | `control-plane/cmd/api/main.go:664-680` | `handleCheckpointStream`: if `payer.Balance >= amount` check passes but the balance changes before the deduction (impossible with current single-lock design, but would be a race if lock granularity were improved). | Low | **OPEN** |

### 1.4 Type System & Consistency Gaps

| # | File | Issue | Severity | Status |
|---|------|-------|----------|--------|
| 21 | `sdk/src/index.ts:2-3` | `KoinAmount = string` type alias is declared but never used. Money fields are typed as `number` throughout, losing precision. | Low | **OPEN** |
| 22 | `sdk/src/index.ts` vs `dashboard/src/api.ts` | Dashboard has a duplicate `api.ts` that will drift from the SDK. The `StreamingPayment` interface already differs: dashboard has `started_at`/`last_checkpoint` fields that the SDK lacks. | Medium | **OPEN** |
| 23 | `koinon-mandate/src/store.rs:142-163` | `authorize_for_agent` returns `Ok(())` when no mandate is found — silently allows unmandated agents to spend freely. This is by design for "principal accounts" but there's no way to distinguish a principal from an agent at the API level. | Medium | **OPEN** |
| 24 | `koinon-mandate/src/store.rs` vs `koinon-mandate/src/chain.rs` | `MandateStore` and `DelegationChain` are separate unsynchronized structures. Revoking in one doesn't update the other. The CLI maintains both, but they can drift. | Medium | **OPEN** |
| 25 | `.gitignore:4` | `Cargo.lock` is gitignored — correct for a library crate but wrong for a binary application. The workspace produces a CLI binary (`koinon`). Lock files should be committed for reproducible builds. | Medium | **OPEN** |

### 1.5 Edge Cases

| # | File | Issue | Severity | Status |
|---|------|-------|----------|--------|
| 26 | `koinon-core/src/koin.rs:22-28` | `from_parts` uses `assert!` — panics in production. `try_from_parts` exists but `from_parts` has many callers including tests and the CLI. | Low | **OPEN** |
| 27 | `koinon-negotiation/src/negotiate.rs:100-106` | `try_conclude` integer division: `diff * 100 / avg` truncates. For small amounts (e.g., 1 Koin difference on 20 Koin avg), the percentage is `5*100/20 = 25%` which is correct, but for 0.5% tolerance scenarios, integer truncation could give false negatives. | Low | **OPEN** |
| 28 | `control-plane/cmd/api/main.go:641` | `handleCheckpointStream`: `elapsed <= 0` returns early with no error, but doesn't prevent rapid-fire checkpointing from accumulating. The `stream.LastCheckpoint = now` is only updated after the transfer (line 683), so calling checkpoint twice in the same second processes the same amount twice. | Medium | **OPEN** |
| 29 | `koinon-settlement/src/stream.rs:186-194` | `resume()` resets `last_checkpoint = now` which prevents accruing time spent while paused. This is correct behavior but undocumented — a user might expect paused time to not count. | Low | **OPEN** |

---

## Part 2: Innovations to Add

### 2.1 Security (P0 — Critical Path)

#### 2.1.1 Signed Mandate Receipts (JWT/COSE)
- **Description**: Generate cryptographically signed mandate receipts that agents can present to third parties as proof of authorization. Use JWT with Ed25519 or COSE_Sign1.
- **Files to modify**: `crates/koinon-core/src/mandate.rs`, new `crates/koinon-mandate/src/receipt.rs`, `control-plane/cmd/api/main.go`
- **Implementation**: Add `MandateReceipt` struct with JWT header/payload/signature. `Mandate::authorize()` returns a signed receipt. Receipts are self-contained (no callback needed) and have short expiry.
- **Priority**: P0

#### 2.1.2 Transaction Audit Trail
- **Description**: Append-only audit log with cryptographic chaining (each entry hashes the previous). Tamper-evident without requiring a blockchain.
- **Files to modify**: `crates/koinon-ledger/src/dag.rs`, `control-plane/cmd/api/main.go`
- **Implementation**: Each transaction gets a `previous_hash` field. `Ledger::append` computes SHA-256 of `previous_hash + tx_bytes`. Expose audit trail via `/audit` endpoint.
- **Priority**: P0

#### 2.1.3 Per-Endpoint Rate Limiting
- **Description**: Token bucket rate limiter per API key on the Go control-plane.
- **Files to modify**: `control-plane/cmd/api/main.go` (new middleware)
- **Implementation**: Add `rateLimitMiddleware` using `golang.org/x/time/rate`. Default: 100 req/s for reads, 10 req/s for writes. Configurable via env vars.
- **Priority**: P0

### 2.2 Performance (P1)

#### 2.2.1 Batched Settlement
- **Description**: Net multiple streaming checkpoints into fewer ledger writes. Instead of one transaction per checkpoint, batch N checkpoints into a single net transfer.
- **Files to modify**: `crates/koinon-settlement/src/stream.rs`, new `crates/koinon-settlement/src/batch.rs`
- **Implementation**: Add `BatchedSettlement` that accumulates checkpoint amounts in memory and flushes to ledger on a configurable interval (e.g., every 60s or every 100 checkpoints). Preserves conservation invariant.
- **Priority**: P1

#### 2.2.2 Connection Pooling for Persistence
- **Description**: The `PersistentLedger` already uses `deadpool-postgres` (a connection pool). Add health checks, max lifetime, and idle timeout configuration.
- **Files to modify**: `crates/koinon-persistence/src/lib.rs`
- **Implementation**: Expose `PoolConfig` with `max_size`, `max_lifetime`, `idle_timeout`. Add `pool.status()` endpoint for monitoring.
- **Priority**: P1

#### 2.2.3 Balance Cache with Invalidation
- **Description**: `balance_of()` replays the entire transaction history on every call — O(n). Add an in-memory balance cache that's updated on append.
- **Files to modify**: `crates/koinon-ledger/src/dag.rs`
- **Implementation**: Add `balances: HashMap<Uuid, Koin>` to `Ledger`. On `append`, debit sender and credit receiver. `balance_of` becomes O(1). Cache is authoritative (no replay needed).
- **Priority**: P1

### 2.3 Developer Experience (P1)

#### 2.3.1 CLI Colors & Formatting
- **Description**: Add colored output, progress indicators, and formatted tables to the CLI using `colored` and `comfy-table` crates.
- **Files to modify**: `crates/koinon-cli/src/main.rs`
- **Implementation**: Color amounts green, errors red, IDs dim. Use `comfy-table` for balance/account listings. Add `--json` flag for machine-readable output.
- **Priority**: P1

#### 2.3.2 Interactive Mode
- **Description**: Add a REPL mode (`koinon interactive`) where users can chain commands without re-launching the process. State persists across commands within the session.
- **Files to modify**: `crates/koinon-cli/src/main.rs`
- **Implementation**: Use `rustyline` for input. Maintain `AppState` across commands. Add tab completion for subcommands.
- **Priority**: P1

#### 2.3.3 Shell Completions
- **Description**: Generate shell completions for bash, zsh, fish, and PowerShell using clap's built-in completion support.
- **Files to modify**: `crates/koinon-cli/src/main.rs`
- **Implementation**: Add `Completions` subcommand using `clap_complete`. Auto-detect shell and install to appropriate directory.
- **Priority**: P2

### 2.4 Observability (P0)

#### 2.4.1 Prometheus Metrics
- **Description**: Expose `/metrics` endpoint with counters, histograms, and gauges for all operations.
- **Files to modify**: `control-plane/cmd/api/main.go`
- **Implementation**: Use `prometheus/client_golang`. Metrics: `koinon_transactions_total`, `koinon_escrows_total`, `koinon_stream_checkpoints_total`, `koinon_request_duration_seconds`, `koinon_account_balance` (gauge), `koinon_mandate_budget_remaining` (gauge).
- **Priority**: P0

#### 2.4.2 Distributed Tracing
- **Description**: Add OpenTelemetry traces to every API request, propagating `traceparent` headers.
- **Files to modify**: `control-plane/cmd/api/main.go`, `sdk/src/index.ts`
- **Implementation**: Use `go.opentelemetry.io/otel`. Each request gets a trace ID. SDK sends `traceparent` header. Export to Jaeger/OTLP.
- **Priority**: P1

#### 2.4.3 Structured Audit Logs
- **Description**: Every state-changing operation emits a structured JSON log with actor, action, resource, before/after state, and outcome.
- **Files to modify**: `control-plane/cmd/api/main.go`
- **Implementation**: Add `audit_log` field to the slog handler. Log: `{actor: api_key, action: "transfer", from: X, to: Y, amount: Z, result: "ok"}`.
- **Priority**: P0

### 2.5 Integration (P1)

#### 2.5.1 Webhook System
- **Description**: Allow external services to register HTTP callbacks for events (escrow released, mandate breached, negotiation concluded).
- **Files to modify**: `control-plane/cmd/api/main.go` (new endpoint + background dispatcher), `dashboard/src/pages/` (webhook management UI)
- **Implementation**: New `webhooks` table/endpoint. Background goroutine fires webhooks with exponential backoff. Includes HMAC signature for verification.
- **Priority**: P1

#### 2.5.2 Event Sourcing
- **Description**: Replace in-memory state with an event log. State is rebuilt by replaying events. Enables time-travel debugging and audit.
- **Files to modify**: `control-plane/cmd/api/main.go` (replace maps with event store), new `control-plane/eventstore/`
- **Implementation**: Each mutation emits an event (`AccountCreated`, `FundsDeposited`, `TransferExecuted`). State is a materialized view of the event stream.
- **Priority**: P2

#### 2.5.3 Outbox Pattern
- **Description**: Ensure exactly-once delivery of events to external systems by writing events to an outbox table in the same transaction as the state change.
- **Files to modify**: `crates/koinon-persistence/src/lib.rs`, `control-plane/cmd/api/main.go`
- **Implementation**: Each `persist_transaction` also writes to `koinon_outbox`. A background poller reads and dispatches, then marks as sent.
- **Priority**: P2

### 2.6 Testing (P1)

#### 2.6.1 Property-Based Tests
- **Description**: Use `proptest` to verify invariants hold for arbitrary inputs (random amounts, random account counts, random operation sequences).
- **Files to modify**: `crates/koinon-settlement/src/`, `crates/koinon-ledger/src/dag.rs`
- **Implementation**: Proptest strategies for `Koin` (valid ranges), `Transaction` (valid nonces), `Escrow` (valid states). Test: "any sequence of valid transfers preserves conservation."
- **Priority**: P1

#### 2.6.2 Fuzzing
- **Description**: Use `cargo-fuzz` to fuzz-parse decimal strings, JSON payloads, and transaction append logic.
- **Files to modify**: `crates/koinon-core/src/koin.rs`, new `fuzz/` directories
- **Implementation**: Fuzz target: `Koin::from_decimal()` with random strings. Fuzz target: `Ledger::append()` with random transactions.
- **Priority**: P1

#### 2.6.3 Chaos Testing
- **Description**: Kill Go API processes mid-transaction, simulate Postgres failures, test recovery.
- **Files to modify**: new `tests/chaos/`, `scripts/chaos.sh`
- **Implementation**: Script that kills the API server at random intervals during `seed.sh`, verifies no data corruption on restart.
- **Priority**: P2

#### 2.6.4 E2E Test Harness
- **Description**: Automated end-to-end tests that start the full stack (Go API + Rust CLI), exercise all workflows, and verify conservation.
- **Files to modify**: new `tests/e2e/`, `.github/workflows/e2e.yml`
- **Implementation**: Docker Compose brings up Go API. Shell script runs CLI commands + curl calls. Final conservation check.
- **Priority**: P1

### 2.7 Documentation (P2)

#### 2.7.1 Interactive API Explorer
- **Description**: Auto-generate OpenAPI spec from Go handler annotations. Serve Swagger UI at `/docs`.
- **Files to modify**: `control-plane/cmd/api/main.go` (annotations + spec generation), new `control-plane/docs/`
- **Implementation**: Use `swaggo` or manually maintain `openapi.yaml`. Serve via embedded Swagger UI.
- **Priority**: P2

#### 2.7.2 Architecture Decision Records
- **Description**: Document key design decisions (why Koin is i128 not decimal, why DAG not chain, why Raft not BFT) as ADRs.
- **Files to modify**: new `docs/adr/`
- **Implementation**: Template: `ADR-001: Title`, `Status`, `Context`, `Decision`, `Consequences`.
- **Priority**: P2

#### 2.7.3 Runbooks
- **Description**: Operational runbooks for common tasks: "How to rotate API keys", "How to recover from Postgres failure", "How to scale the API".
- **Files to modify**: new `docs/runbooks/`
- **Implementation**: Markdown runbooks with step-by-step commands.
- **Priority**: P2

---

## Part 3: Usability & Automation Improvements

### 3.1 Repetitive Workflows to Automate

| Current Manual Step | Proposed Automation |
|---------------------|---------------------|
| `create-account` then `fund-account` then `issue-mandate` (3 commands) | `koinon onboard --principal --agent --budget 1000` (single command) |
| Copy-paste UUIDs between commands | `koinon accounts` lists accounts with labels/names |
| Manual nonce tracking for CLI transfers | Nonces are automatic (already done in `AppState`) |
| Running `seed.sh` manually after `dev.sh` | Auto-seed on first `dev.sh` run (detect empty state) |
| Checking conservation manually | `koinon verify-invariant` command |

### 3.2 Configuration to Auto-Detect

| Config Item | Current | Proposed |
|-------------|---------|----------|
| API base URL | Hardcoded `localhost:8080` | `KOINON_API_URL` env var with auto-detection |
| API key | None in SDK/dashboard | `KOINON_API_KEY` env var, prompt on first use |
| Database URL | `KeystoneConfig` defaults | `DATABASE_URL` env var (standard Postgres convention) |
| Dashboard port | Hardcoded `3000` | Auto-increment if port is busy |
| Rust toolchain | Manual install | `rust-toolchain.toml` pinned version |

### 3.3 Confusing Error Messages

| Current Error | Location | Improved Message |
|---------------|----------|------------------|
| `"nonce mismatch for account X: expected Y, got Z"` | `dag.rs:48` | `"Nonce error: account X sent transaction #Z but expected #Y. Did you submit transactions out of order?"` |
| `"ledger error: invalid amount 0 K: must be positive"` | `dag.rs:33` | `"Transfer amount must be positive. Got 0. Did you forget to specify the amount?"` |
| `"insufficient balance for account X: available 5.000000 K, requested 10.000000 K"` | `dag.rs:128` | `"Account X has 5.00 K but you tried to send 10.00 K. You need 5.00 K more."` |
| `"conservation violated: expected 1000.000000 K, got 995.000000 K"` | `invariant.rs:8` | `"INVARIANT VIOLATION: System total changed from 1000.00 K to 995.00 K (delta: -5.00 K). This is a critical bug — no money should be created or destroyed."` |
| Generic `res.statusText` in SDK | `sdk/src/index.ts` | Include response body in error: `"fundAccount failed (400): amount must be positive"` |

### 3.4 Common Tasks to Combine

| Current Multi-Step Task | Combined Command |
|-------------------------|------------------|
| Create + fund + mandate | `koinon setup-agent --name "compute" --budget 10000 --fund 50000` |
| Fund + transfer | `koinon pay --from A --to B --amount 100` (auto-funds if needed) |
| Create escrow + wait + release | `koinon escrow-and-settle --buyer A --seller B --price 100 --auto-release` |
| RFP + proposal + close + award | `koinon rfp-workflow --requester A --description "GPU" --budget 5000` |

---

## Part 4: Adoption Acceleration

### 4.1 Five-Minute Quickstart Tutorial

```bash
# Step 1: Clone and build (60s)
git clone https://github.com/tpt-solutions/tpt-koinon.git
cd tpt-koinon
cargo build --release

# Step 2: Start the API server (10s)
cd control-plane && go run . &
sleep 2

# Step 3: Create your first agent (5s)
AGENT=$(curl -s -X POST http://localhost:8080/accounts | python3 -c "import sys,json; print(json.load(sys.stdin)['id'])")
echo "Created agent: $AGENT"

# Step 4: Fund it (5s)
curl -s -X POST http://localhost:8080/accounts/fund \
  -H "Content-Type: application/json" \
  -d "{\"account_id\":\"$AGENT\",\"amount\":1000000}"
echo "Funded 1.00 Koin"

# Step 5: Check balance (5s)
curl -s "http://localhost:8080/accounts/balance?account_id=$AGENT"
echo ""

# Step 6: Issue a mandate (5s)
PRINCIPAL=$(curl -s -X POST http://localhost:8080/accounts | python3 -c "import sys,json; print(json.load(sys.stdin)['id'])")
curl -s -X POST http://localhost:8080/mandates \
  -H "Content-Type: application/json" \
  -d "{\"principal_id\":\"$PRINCIPAL\",\"agent_id\":\"$AGENT\",\"max_spend\":500000}"
echo "Mandate issued"

# Step 7: Transfer between agents (5s)
RECIPIENT=$(curl -s -X POST http://localhost:8080/accounts | python3 -c "import sys,json; print(json.load(sys.stdin)['id'])")
curl -s -X POST http://localhost:8080/transfers \
  -H "Content-Type: application/json" \
  -d "{\"from_account\":\"$AGENT\",\"to_account\":\"$RECIPIENT\",\"amount\":50000}"
echo "Transferred 0.05 Koin"

# Step 8: Open the dashboard (5s)
cd ../dashboard && npm install && npm run dev
# Open http://localhost:3000
```

### 4.2 Example Agents

#### TypeScript Agent (Minimal)
```typescript
import { KoinonClient } from "@tpt-solutions/koinon-sdk";

const client = new KoinonClient("http://localhost:8080");

async function main() {
  // Create agent account
  const agent = await client.createAccount();
  console.log(`Agent: ${agent.id}`);

  // Fund it
  await client.fundAccount(agent.id, 1_000_000); // 1.00 Koin

  // Pay for a service
  const provider = await client.createAccount();
  await client.transfer(agent.id, provider.id, 50_000); // 0.05 Koin

  // Check balance
  const balance = await client.getBalance(agent.id);
  console.log(`Balance: ${balance.balance / 1_000_000} Koin`);
}

main().catch(console.error);
```

#### Python Agent (Minimal)
```python
import requests

API = "http://localhost:8080"

def create_account():
    r = requests.post(f"{API}/accounts")
    return r.json()["id"]

def fund(account_id, amount):
    requests.post(f"{API}/accounts/fund", json={
        "account_id": account_id, "amount": amount
    })

def transfer(from_id, to_id, amount):
    r = requests.post(f"{API}/transfers", json={
        "from_account": from_id, "to_account": to_id, "amount": amount
    })
    return r.json()["transaction_id"]

# Create two agents and transfer
agent = create_account()
provider = create_account()
fund(agent, 1_000_000)  # 1.00 Koin

tx_id = transfer(agent, provider, 50_000)  # 0.05 Koin
print(f"Transfer {tx_id} complete")
```

### 4.3 Docker Compose Setup

```yaml
# docker-compose.yml
version: "3.8"
services:
  api:
    build:
      context: ./control-plane
      dockerfile: Dockerfile
    ports:
      - "8080:8080"
    environment:
      - KOINON_API_KEY=${KOINON_API_KEY:-dev-key-12345}
      - DATABASE_URL=postgres://tpt:koinon@postgres:5432/koinon
    depends_on:
      - postgres

  dashboard:
    build:
      context: ./dashboard
      dockerfile: Dockerfile
    ports:
      - "3000:3000"
    environment:
      - VITE_API_URL=http://localhost:8080

  postgres:
    image: postgres:16-alpine
    environment:
      POSTGRES_DB: koinon
      POSTGRES_USER: tpt
      POSTGRES_PASSWORD: koinon
    volumes:
      - pgdata:/var/lib/postgresql/data
    ports:
      - "5432:5432"

volumes:
  pgdata:
```

### 4.4 GitHub Template Repository

Create a `tpt-koinon-template` repo containing:
- `src/agent.ts` — minimal TypeScript agent
- `src/agent.py` — minimal Python agent
- `docker-compose.yml` — full stack
- `Makefile` — build, test, run targets
- `.github/workflows/ci.yml` — test the template builds
- `README.md` — 5-minute quickstart

### 4.5 npm/PyPI Publish Strategy

**npm (`@tpt-solutions/koinon-sdk`)**:
1. Ensure `sdk/package.json` has `files`, `exports`, `prepublishOnly` (already done)
2. Add `registry` field pointing to npmjs.org
3. Run `npm publish --access public`
4. CI: on tag push to `master`, auto-publish to npm

**PyPI (`tpt-koinon`)**:
1. Create `sdk/python/` with a thin wrapper around the REST API
2. Use `maturin` or `setuptools` for packaging
3. Publish to PyPI on tag
4. CI: `python -m build && twine upload`

### 4.6 Landing Page / Documentation Site

- Use **Docusaurus** or **VitePress** for a documentation site
- Structure:
  - **Home**: Hero + 3 value props (Nano-denominated, Formally verified, Agent-native)
  - **Quickstart**: The 5-minute tutorial above
  - **Concepts**: Koin, Mandate, DAG, Conservation Invariant
  - **API Reference**: Auto-generated from OpenAPI spec
  - **SDK Reference**: Auto-generated from TypeScript types
  - **Examples**: Agent examples in TS/Python
  - **Architecture**: System diagram, crate dependency graph
  - **Runbooks**: Operational guides
- Deploy to GitHub Pages or Vercel
- Add search via Algolia DocSearch

---

## Part 5: Priority Matrix

| Priority | Items | Effort | Impact |
|----------|-------|--------|--------|
| **P0** | Fix conservation violation in `handleReleaseEscrow` (#2), add API key to SDK/dashboard (#14, #15), signed mandate receipts (#2.1.1), Prometheus metrics (#2.4.1), structured audit logs (#2.4.3) | 2-3 weeks | Critical — blocks any production use |
| **P1** | Balance cache (#2.2.3), property-based tests (#2.6.1), batched settlement (#2.2.1), CLI colors (#2.3.1), E2E test harness (#2.6.4), rate limiting (#2.1.3) | 3-4 weeks | High — developer adoption |
| **P2** | Shell completions (#2.3.3), OpenAPI explorer (#2.7.1), ADRs (#2.7.2), event sourcing (#2.5.2), Docker Compose (#4.3), landing page (#4.6) | 4-6 weeks | Medium — polish and documentation |

---

## Part 6: Repo Hygiene

- **`todo 1260722.md`**: Stray file at root. Should be deleted or merged into `todo.md`.
- **`Cargo.lock`**: Currently gitignored. Should be committed for reproducible builds since this is a binary application.
- **Dashboard `api.ts` vs SDK `index.ts`**: Duplicate type definitions. Dashboard should import from the SDK package or use a shared types package.
- **Missing `go.mod` dependencies**: `go.sum` exists but `go.mod` only lists `github.com/google/uuid` — the test file uses `net/http/httptest` which is stdlib but the module path should be verified.
- **No `rust-toolchain.toml`**: README says Rust 1.97+ but no toolchain file to enforce this.
- **No `.env.example`**: Environment variables (API keys, database URL) have no documentation of expected values.
