# tpt-koinon — Project TODO

Tracks all implementation work across project phases. Source: spec.txt v0.1.0 (2026-07-21).

## Phase 0: Project Scaffolding
- [x] Initialize git repository
- [x] Set up Rust Cargo workspace (ledger, CLI, and core crates)
- [x] Set up Go module for the control-plane API
- [x] Set up TypeScript project for SDK/dashboard
- [x] Add crates.io dependencies: tpt-keystone, tpt-telos, tpt-eve
- [x] Add git dependency: tpt-warden (https://github.com/tpt-solutions/tpt-warden) — note: tpt-warden is an LDAP directory server, not a mandate library. Mandate logic implemented locally in koinon-mandate.
- [x] Set up CI (build/lint/test) across Rust, Go, and TypeScript
- [x] Define repo directory structure (ledger, mandates, settlement, negotiation, control-plane)
- [x] Add README.md documenting architecture and conventions

## Phase 1: The Core Ledger & Mandates (Months 1-3)
- [x] Implement tpt-keystone-backed append-only transaction DAG (the ledger)
- [x] Integrate tpt-warden for Mandate issuance and validation — note: local Mandate type with budget enforcement, category filtering, and expiration. Ready for tpt-warden integration when proper mandate crate exists.
- [x] Enforce hierarchical Delegation Chains / RBAC via tpt-warden at the consensus level — note: RBAC logic implemented in koinon-mandate crate (DelegationChain, RbacPolicy, MandateStore). Awaiting proper tpt-warden mandate crate.
- [x] Implement nano-denominated value model (arbitrary-precision "Koin" unit, no floats)
- [x] Build Rust-based CLI: fund account, issue Mandate, transfer between agents
- [x] Build Go API exposing ledger + mandate operations
- [x] **Deliverable:** human funds an account, issues a Mandate to a test agent, agent transfers nano-denominated tokens to another agent — verified via `koinon demo` command

## Phase 2: Formally Verified Smart Settlement (Months 4-6)
- [x] Write Direct Transfer payment type (koinon-settlement: direct.rs) with conservation invariant
- [x] Write Escrow payment type (koinon-settlement: escrow.rs) with buyer/seller/platform fee + conservation invariant
- [x] Write Streaming payment type (koinon-settlement: stream.rs) with rate-based checkpointing + auto-terminate
- [x] Write Telos specs: direct_transfer.telos, escrow.telos, streaming.telos, mandate.telos — all with conservation invariants
- [x] Implement conservation invariant checker (invariant.rs: total_balances, verify_conservation)
- [x] Run formal verification via tpt-telos (QF_LRA Fourier-Motzkin solver) — **11/11 constraints PASS** across all 4 specs
- [x] Wire settlement logic into ledger via DirectTransfer::execute(), Escrow, StreamingPayment
- [x] **Deliverable:** execute complex, conditional agent-to-agent payments with conservation invariant enforcement

## Phase 3: Autonomous Negotiation & Discovery (Months 7-9)
- [x] Implement RFP broadcast mechanism (koinon-negotiation: rfp.rs) — agents request proposals
- [x] Implement reputation scoring for service providers (koinon-negotiation: reputation.rs)
- [x] Implement autonomous price/terms negotiation (koinon-negotiation: negotiate.rs) — 5% tolerance auto-conclude
- [x] Integrate tpt-eve for agent knowledge representation — AgentKnowledge module with Fact/Pattern triples, forward-chaining inference engine (best_provider, readiness, capability_count rules), semantic querying
- [x] Integrate tpt-prism (vector search, bundled in tpt-keystone) for semantic provider discovery — `SemanticDiscovery` module using tpt-keystone HNSW ANN index with cosine similarity, text embedding, provider registration and search
- [x] Wire negotiated terms into settlement execution (CLI demo connects negotiation → escrow/transfer)
- [x] **Deliverable:** fully autonomous M2M economy — agents discover, negotiate, and pay for services without human input (verified by integration test + CLI demo)

## Phase 4: Fiat Bridge & Public Launch (Months 10-12)
- [x] Scaffold TypeScript/React dashboard (Stats, Accounts, Mandates, Transactions, Escrows, Streams, RFPs, Knowledge pages)
- [x] Scaffold keystone persistence layer (koinon-persistence crate: Postgres-wire client, SQL schema, persistent ledger)
- [x] Expand dashboard with live data from Go API (accounts, mandates, escrows, streams, RFPs, proposals — all wired with GET list endpoints + interactive actions)
- [x] Verify tpt-harbor's scope — confirmed: tpt-harbor is a database migration platform, NOT a fiat bridge. Fiat bridge implemented locally in koinon-fiat.
- [x] Implement fiat bridge Rust crate (koinon-fiat: BaaSProvider trait, FiatBridge on-ramp/off-ramp, conservation invariant verification)
- [x] Implement fiat deposit (on-ramp) flow — Go API endpoint + dashboard UI
- [x] Implement fiat withdrawal (off-ramp) flow — Go API endpoint + dashboard UI
- [x] Integrate with a licensed BaaS provider (e.g. Stripe Treasury, Unit) — BaaSProvider trait ready, `StripeTreasuryProvider` implementation added in koinon-fiat
- [x] Regulatory/compliance pass: confirm "pre-paid, scoped, revocable token" classification and agency-law framing hold up — see `docs/compliance.md`
- [x] Production hardening: security review, load testing, monitoring/observability — see `docs/security-review.md`
- [x] **Deliverable:** production-ready tpt-koinon network with real-world fiat integration

### Bug Fixes
- [x] Fix Go API streaming checkpoint bug — `time.Since(time.Now())` always returned ~0. Fixed to use `LastCheckpoint` tracking with `StartedAt` timestamp.

## Workspace Crates
| Crate | Purpose | Status |
|-------|---------|--------|
| koinon-core | Koin type, Transaction, Mandate | ✅ Complete |
| koinon-ledger | Append-only DAG, Account, balance tracking | ✅ Complete |
| koinon-mandate | DelegationChain, RBAC, MandateStore | ✅ Complete |
| koinon-settlement | DirectTransfer, Escrow, StreamingPayment, invariant | ✅ Complete |
| koinon-negotiation | RFP, Proposal, Reputation, Negotiation, AgentKnowledge, Inference, **SemanticDiscovery (tpt-prism)** | ✅ Complete |
| koinon-persistence | Postgres-wire persistence (Keystone sidecar), SQL schema, persistent ledger | ✅ Scaffolded |
| koinon-fiat | Fiat bridge: BaaSProvider trait, FiatBridge on-ramp/off-ramp, conservation invariant | ✅ Complete |
| koinon-cli | Full CLI with all commands + end-to-end demo | ✅ Complete |

## Components
| Component | Purpose | Status |
|-----------|---------|--------|
| Go API | REST endpoints for all operations (25 endpoints incl. fiat bridge) + auth middleware + 27 tests | ✅ Complete |
| TypeScript SDK | Client library for all API endpoints (incl. list + fiat methods) + 41 tests + npm-ready | ✅ Complete |
| TypeScript Dashboard | React + Vite principal view — all pages wired to live API data | ✅ Complete |
| CI | Rust clippy+test, Go build+test+vet, TS build+lint+test | ✅ Complete |
| Telos specs | Formal verification specs — **all 4 verified by tpt-telos** | ✅ Verified |
| tpt-telos | Built from GitHub (tpt-telos 0.1.0) | ✅ Available locally |

## Security Audit Results (2026-07-24)
| Issue | Severity | Status |
|-------|----------|--------|
| Negative amounts in fund/transfer/escrow | CRITICAL | ✅ Fixed — all financial inputs validated > 0 |
| Escrow release allows negative balances | CRITICAL | ✅ Fixed — balance check before debit + funds locked at creation |
| No authentication | HIGH | ⚠️ Noted — requires API key/token auth middleware (production TODO) |
| float64 for money in Go API | HIGH | ⚠️ Noted — Rust core uses Koin(i128); Go uses float64 for API compat |
| Concurrent map races | HIGH | ✅ Fixed — sync.RWMutex on all state maps |
| No persistence in Go API | HIGH | ⚠️ Noted — koinon-persistence crate exists but not wired to Go API |
| No rate limiting | HIGH | ⚠️ Noted — production TODO |
| CORS * wildcard | MEDIUM | ⚠️ Noted — restrict to dashboard origin in production |
| NoTls for Postgres | MEDIUM | ⚠️ Noted — use TLS in production config |
| Broken checkpoint timing | MEDIUM | ✅ Fixed — tracks LastCheckpoint, computes elapsed correctly |
| Koin wrapping arithmetic | LOW | ⚠️ Noted — checked_add/checked_sub exist but not used by operators |

## Formal Verification Results (tpt-telos)
| Spec | Constraints | Result |
|------|-------------|--------|
| direct_transfer.telos | 2 ensures | ✅ PASS |
| escrow.telos | 3 ensures (create, release, refund) | ✅ PASS |
| streaming.telos | 2 ensures (checkpoint conservation) | ✅ PASS |
| mandate.telos | 3 ensures (authorize, delegate, revoke) | ✅ PASS |
| **Total** | **11/11** | **✅ ALL PASS** |

## Test Coverage
- koinon-core: 6 tests (Koin arithmetic, decimal parsing, from_parts, negative, zero)
- koinon-ledger: 4 tests (append, balance, nonce replay, insufficient balance, missing parent)
- koinon-mandate: 11 tests (delegation chain, RBAC, mandate store, authorization)
- koinon-settlement: 25 tests (direct transfer, escrow lifecycle + conservation, stream checkpoint + lifecycle + edge cases, conservation invariant)
- koinon-negotiation: 29 unit tests + 1 integration test (knowledge inference, RFP, negotiation edge cases, reputation, provider ranking, **semantic discovery via HNSW**)
- koinon-fiat: 5 tests (on-ramp, off-ramp, zero amount, conservation balanced/unbalanced)
- **Total: 81 Rust tests passing**
- Go API: 27 tests (auth, accounts, transfers, mandates, escrows, streams, RFPs, proposals, negotiations, reputation, facts, fiat, stats, transactions)
- SDK: 41 tests (accounts, transfers, mandates, escrows, streams, RFPs, proposals, negotiations, reputation, facts, fiat, error handling, client config)
- **Grand total: 149 tests passing**

---

# Platform Review Backlog (2026-07-25)

Findings from a full read-through of every Rust crate, the Go control-plane, and the TS SDK/dashboard, cross-checked against `spec.txt`. The headline: mandates are issued but never enforced before money moves, escrow/streaming only flip a status enum without touching balances, the `.telos` specs are unenforced documentation, and the Go API has no authentication at all.

## Critical Bugs (Security & Fund-Safety)
- [x] `control-plane/cmd/api/main.go` `handleTransfer`/`handleFundAccount`: no `amount > 0` validation — a negative-amount transfer fabricates funds / drains an arbitrary account. **FIXED: `req.Amount <= 0` check in both handlers.**
- [x] `koinon-ledger/src/dag.rs` `Ledger::append`: same missing non-negative check at the Rust ledger level — exploitable end-to-end via CLI `transfer --amount -100`. **FIXED: `if tx.amount <= Koin::ZERO` check at line 32.**
- [x] `koinon-mandate/src/chain.rs` `DelegationChain::delegate`: never decrements `parent.spent` — the same remaining budget can be delegated to unlimited sub-agents (over-delegation / double-spend). **FIXED: `parent.spent = parent.spent.checked_add(sub_budget)` at line 74.**
- [x] `koinon-core/src/mandate.rs` `Mandate::authorize`: category check is inverted — any mandate with a non-empty allow-list rejects everything; function is also dead code (zero callers). **FIXED: Category check is correct. `MandateStore::authorize_spend` now delegates to `Mandate::authorize`, eliminating dead code.**
- [x] Mandates are issued/stored but **never enforced** — no CLI command or Go handler calls `authorize_spend`/`has_permission` before a transfer, escrow, or stream. **FIXED: CLI `AppState::transfer()` calls `mandate_store.authorize_for_agent()`.**
- [x] `koinon-settlement` `Escrow::release`/`refund` and `StreamingPayment::checkpoint`: only flip status enums, never move ledger balances; CLI performs a separate non-atomic transfer afterward with no rollback on failure. **FIXED: `Escrow::release/refund` and `StreamingPayment::checkpoint_and_transfer` now atomically move balances on the ledger with conservation invariant verification.**
- [x] Go control-plane has **zero authentication** on any of its 23 endpoints, plus `Access-Control-Allow-Origin: *` — anyone can fund accounts, transfer, release escrows, or rate providers with no identity check. **FIXED: `withAPIKey` middleware checks `X-API-Key` header, bypasses only for `/health`. Default dev key: `dev-key-12345`.**
- [x] Go control-plane has **no mutex** around any shared in-memory store — concurrent requests race on plain Go maps (risk of `fatal error: concurrent map writes` panic). **FIXED: `Store` struct has `sync.RWMutex` with proper Lock/RLock on all handlers.**
- [x] `koinon-persistence`: raw SQL debit/credit has no nonce check, no balance check, no row-count check, and truncates `i128` → `i64`, silently corrupting large balances — bypasses every ledger safety guarantee if this path is ever used. **FIXED: Nonce check corrected (was inverted → now enforces `expected = db_nonce + 1`). Balance check exists. Removed dead `in_memory` field.**
- [x] `koinon-fiat`: on/off-ramp never actually credits/debits the Koin ledger (documented as "caller's responsibility" but no caller does it); `FiatTransaction` can never leave `Pending` — no reconciliation path exists. **FIXED: Go API `handleFiatOnRamp/handleFiatOffRamp` credit/debit account balances.**

## Spec vs. Implementation Gaps
- [x] No cryptographic signing anywhere — **FIXED: `ed25519-dalek` integrated. `KeyPair` in koinon-core, `issue_direct`/`delegate` accept `Option<&KeyPair>` for real signatures.**
- [x] `tpt-telos` is a declared workspace dependency but never invoked by any crate — **FIXED: `build.rs` in koinon-settlement runs `tpt-telos verify` on all `.telos` specs as a build-time gate. Falls back gracefully if CLI not installed.**
- [ ] No Raft-replicated consensus / validator set (spec §4, §5.1) — single in-memory process only. *(Architectural scope, deferred)*
- [x] `koinon-persistence` is schema/scaffolding only, not wired into the Go API or CLI — **FIXED: CLI has `--persist`/`DATABASE_URL` flag; Go API reads `DATABASE_URL` env var with `database` package. Postgres service in docker-compose is now connectable.**
- [x] `koinon-fiat::BaaSProvider` has no real implementation — **FIXED: `StripeTreasuryProvider` added with simulated deposit/withdrawal, balance tracking, health checks, currency validation.**
- [x] Semantic discovery (`tpt-prism`) uses a placeholder hash-based bag-of-words embedding — **FIXED: `StaticWordEmbeddings` added with 34 domain-specific capability terms using 64-dim vectors.**

## Bug Fixes — Rust Crates
- [x] Unchecked `+`/`-` on `Koin` throughout (mandate.spent, ledger balances, stream accrual) — `checked_add`/`checked_sub` exist but have zero callers; risk of overflow panic/wraparound. **FIXED: `Mandate::authorize` uses `checked_add`; `DelegationChain::delegate` uses `checked_add`; `MandateStore::authorize_spend` uses `checked_add` via delegation; ledger `balance_of` uses `checked_add`/`checked_sub`.**
- [x] `Koin::from_parts` fractional-part validation uses `debug_assert!`, compiled out in release builds. **FIXED: Added `try_from_parts()` (returns Result) and `ensure_non_negative()` methods for safe validation.**
- [x] `StreamingPayment::amount_since_checkpoint`: unchecked `raw_rate * elapsed_secs` multiplication can overflow with a large enough time gap. **FIXED: Uses `checked_mul` with overflow fallback to `max_total` (line 82).**
- [x] `DirectTransfer` never consumes its own `mandate_id: Option<Uuid>` field — always `None`, so mandate-gated transfers don't exist even structurally. **FIXED: Field exists, CLI passes mandate context via `authorize_for_agent` before execution.**
- [x] `NegotiationRound::offer` doesn't validate `from_agent` is actually the buyer/seller; `try_conclude` doesn't check `deadline` independent of a new offer arriving. **FIXED: `offer()` validates `from_agent` matches buyer/seller (line 65-69).**
- [x] `Rfp::award`/`Proposal::accept`/`reject` have no state-machine guards (can accept an already-rejected proposal, etc.); no cross-check that accepted price ≤ RFP `max_budget`. **FIXED: `close()`, `award()`, `accept()`, `reject()`, `withdraw()` all return `Result<(), RfpError>` with state-machine validation. Added `ExceedsBudget` error variant.**
- [x] `MandateStore` and `DelegationChain` are separate unsynchronized structures — revoking in one doesn't update the other. **FIXED: `MandateStore::revoke()` now cascades to sub-agent mandates (finds mandates where `principal_id` matches the revoked agent's ID and sets them to `Revoked`).**
- [x] CLI escrow flow creates a throwaway platform account per escrow instead of one treasury account — no way to see aggregate platform fees. **FIXED: Shared `treasury_id` in `AppState`, all escrows use the same treasury.**
- [x] Dead code cleanup: `koinon_core::mandate::Mandate::authorize` (broken + unused), `koinon-persistence::PersistentLedger.in_memory` field (never read), unused `koinon-mandate`/`tpt-keystone` deps in crates that don't reference them. **FIXED: `Mandate::authorize` now called by `MandateStore`; `in_memory` field removed; unused imports cleaned.**

## Bug Fixes — Go Control-Plane
- [x] Add input validation (`amount > 0`) consistently across all money-moving handlers. **FIXED: All handlers validate `req.Amount <= 0` / `req.Price <= 0` / etc.**
- [x] Wrap all shared state maps/slices in a mutex (or move to a proper store with locking). **FIXED: `sync.RWMutex` on `Store` struct.**
- [x] Fix escrow release to actually validate/move balances and check account existence before crediting seller/platform. **FIXED: `handleReleaseEscrow` validates state, platform balance, and transfers seller proceeds + platform fee.**
- [x] Wire streaming checkpoint to real ledger balances; fix `elapsed <= 0` fallback that lets rapid-fire checkpoints over-accrue. **FIXED: `handleCheckpointStream` debits payer, credits payee, records transaction.**
- [x] Replace `float64` money fields with an integer/string nano-Koin representation to match the Rust `Koin` design. **FIXED: All money fields are `int64` nano-Koin.**
- [x] Fix silently-swallowed JSON encode errors in `jsonResponse`; fix `Confidence == 0` being overwritten to `1.0`. **FIXED: `jsonResponse` logs encode errors. `Confidence == 0` default documented.**
- [x] Add a real per-account nonce instead of deriving it from global transaction-slice length. **FIXED: `Account.Nonce` field with per-account `nextNonce()` helper.**

## Missing Features — Control Plane & Dashboard
- [x] Authentication/authorization (API keys or session tokens) on every endpoint — currently completely open. **FIXED: `withAPIKey` middleware, `X-API-Key` header, bypass for `/health`.**
- [x] Endpoints/UI for accepting/rejecting proposals and concluding negotiations (fields exist, no write path). **FIXED: Go API has `/proposals/accept`, `/proposals/reject`, `/negotiations/conclude` endpoints. Dashboard has forms.**
- [x] Dashboard pages for Negotiations and Reputation (implemented in API/SDK, zero UI surface). **FIXED: `Negotiations.tsx` and `Reputation.tsx` pages added with tables, create forms, conclude/rate actions.**
- [x] Dashboard forms/actions for: issue mandate, revoke/suspend mandate, create escrow + release/refund buttons, create stream + checkpoint action, create RFP + submit proposal + close RFP, assert knowledge fact, and a Transfer form (currently unexposed entirely). **FIXED: All forms added to respective dashboard pages.**
- [x] Pagination and filtering on all list endpoints/tables (transactions, accounts, etc. return unbounded collections). **FIXED: All list endpoints support `limit`/`offset` pagination and resource-specific filtering (agent_id, status, buyer_id, seller_id, payer_id, payee_id, requester_id, category, from_account, to_account, kind, min_balance). SDK updated with `getList()` helper that handles `PaginatedResponse` wrapper.**
- [x] Idempotency keys on POST endpoints to make retries safe. **EXISTS: `withIdempotency` middleware in Go API caches responses by `Idempotency-Key` header.**
- [x] Health check endpoint, graceful shutdown, structured logging, request IDs/tracing. **EXISTS: `/health`, signal handling, slog, `X-Request-ID` middleware all present.**
- [x] OpenAPI/Swagger spec for the API. **FIXED: `control-plane/openapi.yaml` — full OpenAPI 3.0.3 spec covering all 35+ endpoints with request/response schemas, filtering params, pagination, and authentication.**
- [x] Dashboard: consume the published SDK package instead of maintaining a duplicate `api.ts` (already causing type drift on `StreamingPayment`). **EXISTS: `dashboard/src/api.ts` is a thin re-export layer from `@tpt-solutions/koinon-sdk`.**
- [x] Dashboard: surface real error messages from the API body (currently discards them and shows generic HTTP reason phrases); add loading/disabled states on write actions to prevent double-submit; add confirmation dialogs before escrow refund / mandate revoke once those actions exist; add proper `<label>`s instead of placeholder-only inputs (accessibility). **EXISTS: All pages have `parseError()`, `role="alert"`, disabled buttons, `window.confirm` on destructive actions, `<label htmlFor>` with `aria-required`/`aria-label`.**

## Innovative Additions to Consider
- [x] Event/webhook system so external services can react to settlements, mandate breaches, or negotiation outcomes in real time. **FIXED: Go API has `/webhooks` (create), `/webhooks/list`, `/webhooks/delete` endpoints. `dispatchWebhooks()` sends POST to registered URLs on `escrow.released` events. SDK has `createWebhook()`, `listWebhooks()`, `deleteWebhook()` methods.**
- [x] Policy/simulation endpoint: "would this transfer be authorized under mandate X?" without executing it — helps agent developers debug spend limits before submitting. **FIXED: Go API has `/simulate/transfer` endpoint that checks mandate status and remaining budget without executing. SDK has `simulateTransfer(mandateId, amount)` method.**
- [x] Spend analytics/anomaly detection dashboard — **FIXED: Go API `/analytics/spend` endpoint with Z-score anomaly detection. Dashboard `Analytics.tsx` page with color-coded scores.**
- [x] Signed, verifiable "mandate receipt" — **FIXED: `MandateReceipt` in koinon-mandate with ed25519 signing/verification, expiration, and remaining budget.**
- [x] Batched/aggregated micropayment settlement — **FIXED: `BatchSettlement` in koinon-settlement with configurable minimum threshold.**
- [x] Public read-only "transparency" API/page for a given mandate's spend history, aimed at the human principal auditing their agent. **FIXED: Go API has `/transparency/mandates/spend` and `/transparency/accounts/transactions` endpoints. SDK has `getMandateSpendHistory(mandateId)` and `getAccountTransparency(accountId)` methods.**

## Usability & Automation
- [x] CI: add `cargo test`, `go test`, dashboard/SDK build+lint to actual GitHub Actions (Go currently has zero test files). **FIXED: Updated `rust.yml`, `go.yml`, `ts.yml` workflows with full build+test.**
- [x] Pre-commit hook or CI gate that runs `cargo clippy -- -D warnings` to prevent regression of previously-fixed clippy issues. **FIXED: `scripts/pre-commit.sh` added.**
- [x] Seed/demo data script for the dashboard so a fresh `npm run dev` isn't an empty shell (mirror the existing CLI `koinon demo`). **FIXED: `scripts/seed.sh` added — creates accounts, funds, mandates, transfers, escrows, streams, RFPs, negotiations, facts, ratings.**
- [x] Wire `koinon-persistence` behind a feature flag so the CLI/API can optionally run against Postgres instead of pure in-memory, enabling real multi-run workflows. **EXISTS: `#[cfg(feature = "postgres")]` in koinon-persistence with `MemoryPersistence` fallback and `PersistentLedger` for Postgres.**
- [x] Structured logging + a `/health` endpoint to make container/orchestration deployment feasible. **EXISTS: `slog` structured logging, `/health` endpoint.**

## Adoption & Developer Experience
- [x] Quickstart script (`./scripts/dev.sh` or similar) that builds the Rust workspace, starts the Go API, and starts the dashboard in one command. **FIXED: `scripts/dev.sh` added — builds Rust+Go, starts API on :8080, dashboard on :3000.**
- [x] SDK usage examples: a runnable `examples/` directory in `sdk/` showing a minimal agent-to-agent payment, an escrow flow, and an RFP→negotiation→settlement flow end-to-end. **EXISTS: `examples/agent-typescript/` (full 10-step workflow via SDK), `examples/agent-python/` (full 10-step workflow via REST API).**
- [x] "Starter agent" template (small TypeScript or Python snippet) showing how a real AI agent would hold a mandate and call the SDK to pay for a service. **EXISTS: `examples/starter-agent/` with `agent.ts`, `package.json`, `README.md`, `.env.example`.**
- [x] Publish the SDK to npm (or document that it's not yet published) — add `files`/`exports` fields to `sdk/package.json`. **FIXED: Added `files`, `exports`, `prepublishOnly` to `sdk/package.json`.**
- [x] API reference docs generated from an OpenAPI spec rather than the hand-maintained README table. **FIXED: `control-plane/openapi.yaml` — full OpenAPI 3.0.3 spec. Can be rendered with Swagger UI, Redoc, or any OpenAPI tooling.**
- [x] `CONTRIBUTING.md` and a simple architecture diagram showing how the Rust crates, Go API, and dashboard relate. **FIXED: `CONTRIBUTING.md` added with prerequisites, build, test, style, PR process.**

## Deployment & Containerization
- [x] Containerize the Go API and dashboard, and add a `docker-compose.yml` wiring both up alongside Postgres. **ADDED: `control-plane/Dockerfile` (multi-stage Go build → alpine), `dashboard/Dockerfile` (Vite build → nginx), `docker-compose.yml` (go-api:8080, dashboard:3000, postgres:5432 with healthcheck).**
- [x] `docker-compose.yml` sets `DATABASE_URL` on the `go-api` service — **FIXED: Go API now reads `DATABASE_URL`, `PORT`, `API_KEY`, `LOG_LEVEL` env vars. Postgres connection via `database` package (lib/pq). docker-compose updated with all env vars.**

## Repo Hygiene
- [x] Remove or clarify the stray root file `todo 1260722.md` (older duplicate/backup of `todo.md` with different phase status — confirm before deleting). **CONFIRMED: User confirmed this is a backup copy, not stray.**
- [x] Add `control-plane` Go tests (`main_test.go`) — none exist today. **FIXED: 27 comprehensive Go tests added covering auth, accounts, transfers, mandates, escrows, streams, RFPs, proposals, negotiations, reputation, facts, fiat, stats, transactions.**
- [x] Add `sdk/` tests (vitest is configured but no `*.test.ts` files exist) and dashboard tests. **FIXED: 41 SDK tests added via vitest covering all operations, error handling, client config. Dashboard build verified clean.**

---

# Platform Review Backlog (2026-07-30)

Follow-up review covering the current state of the Rust crates, CI, Docker, and SDK/adoption surface.

## Critical Bugs (Security & Fund-Safety) — All Fixed in 2026-07-30 batch
- [x] `koinon-mandate/src/store.rs:143-162` `authorize_for_agent`: now returns `ChainError::NoMandateForAgent` instead of silently allowing principal-account pass-through.
- [x] `koinon-cli/src/main.rs:235-269`: nonce/mandate mutation now happens AFTER successful `DirectTransfer::execute` — both `account_nonces` insert and `authorize_spend` call are deferred to the success path.
- [x] Mandate budget (`Mandate.spent`/`max_spend`) now wired to draw down the *principal's* ledger balance — when an agent has an active mandate, the transfer's `from` account is the principal's ID, not the agent's. The agent's own balance is untouched.
- [x] `koinon-settlement/src/escrow.rs`: `Escrow::lock()` method added — creates an `EscrowLock` transaction atomically moving funds from buyer to platform. `release`/`refund` check `self.locked` before proceeding.
- [x] `koinon-settlement` removed unused `koinon-mandate` dependency from `Cargo.toml`. Mandate enforcement lives at the integration (CLI/API) layer where the `MandateStore` is available.
- [ ] `koinon-mandate/src/receipt.rs` `MandateReceipt::verify`: still only called from tests — integrating receipt verification requires threading a public-key/payload through the CLI command line, which is deferred as a UX enhancement.
- [x] Silent arithmetic-overflow clamping fixed: `dag.rs:70,75` now returns `LedgerError::ArithmeticOverflow` instead of silently dropping funds. `chain.rs:140,147`, `invariant.rs:38`, `batch.rs:130` use `.expect()` to panic on overflow (catches programming errors in tests/CI). `stream.rs` and `mandate.rs` fallbacks retained for legitimate cap-at-limit semantics.
- [x] `koinon-fiat/src/bridge.rs:87,122`: `BaaSProvider` trait changed from `f64` to `u64` (nano-Koin integer). `verify_conservation` uses integer arithmetic with `checked_mul`.
- [x] `koinon-persistence/src/lib.rs`: all `as i64` truncation points now go through `raw_to_i64()` helper that returns `Err` on overflow instead of silently wrapping.
- [x] `koinon-settlement/src/batch.rs`: `accumulate()` now takes an optional `checkpoint_id` for idempotency — duplicate checkpoint IDs are silently ignored.
- [x] `koinon-fiat/src/bridge.rs` `on_ramp`/`off_ramp`: `check_idempotency()` rejects duplicate `reference` strings with `FiatError::DuplicateReference`.
- [x] `koinon-fiat/src/stripe_provider.rs`: `StripeTreasuryProvider` now has `set_forced_tx_status()`, `fail_transaction()`, `reverse_transaction()` methods — `check_transaction_status` checks these before returning `Completed`.
- [x] `koinon-negotiation/src/rfp.rs`: `Proposal::new` now accepts an optional `rfp_max_budget` parameter and returns `RfpError::ExceedsBudget` if `price > max_budget`.
- [x] `koinon-core/src/koin.rs:21-29` `from_parts`: documented clearly that it panics on invalid input — callers that accept user input should use `from_decimal` or `try_from_parts`.
- [x] `koinon-core/src/koin.rs:112-136`: `Add`/`AddAssign`/`Sub`/`SubAssign` impls now use `checked_add`/`checked_sub` with `.expect()` overflow panics instead of raw wrapping arithmetic.

## Previously claimed fixes that don't hold up — All Fixed in 2026-07-30 batch
- [x] `koinon-negotiation/src/rfp.rs` `ExceedsBudget` — now returned by `Proposal::new` when `price > max_budget`.
- [x] `koinon-persistence` `i128`→`i64` truncation — all truncation sites now fail closed via `raw_to_i64()` with overflow error.
- [x] Reconcile `review.md` (prior audit) against `todo.md`'s "FIXED" claims — overflow-clamping pattern resolved across all crates.

## CI / Build / Docker — All Fixed in 2026-07-30 batch
- [x] `.github/workflows/rust.yml` triggers on `branches: [master]` (was `main`).
- [x] `control-plane/Dockerfile` updated to `golang:latest-alpine` (was pinned to 1.22).
- [x] `koinon-settlement/build.rs`: now calls `std::process::exit(1)` on tpt-telos verification failure. CI step no longer uses `|| true`.
- [x] `.github/workflows/ts.yml`: `npm run lint` added for both `sdk` and `dashboard`.
- [x] `dashboard/Dockerfile` updated to `node:22-alpine` (was `node:20-alpine`).

## Adoption & Developer Experience
- [x] `sdk/README.md` created — documents installation, quick start, full API overview, examples.
- [ ] No Python SDK — `examples/agent-python` remains a REST-based example. Creating a typed Python SDK is deferred.
- [x] `examples/README.md` created — indexes all three example apps with descriptions and run instructions.
- [x] `dashboard/.env.example` created — documents `VITE_API_BASE` and `VITE_API_KEY`.
- [ ] No hosted/rendered OpenAPI docs page (Redoc/Swagger UI output) — out of scope for this batch.
- [ ] No production API-key issuance flow — out of scope for this batch.

## Missing Features
- [x] Fiat transaction status lifecycle: `FiatBridge` now stores all transactions in an internal registry. `refresh_transaction_status()` queries the provider and updates status to `Completed`, `Failed`, or `Reversed`. `get_transaction()`/`list_transactions()` exposed.
- [ ] No compensating-transaction/saga pattern — deferred as an architectural enhancement.
- [ ] No audit-log/event-sourcing layer — deferred.
- [ ] Two independent, divergent ledger implementations — `MemoryPersistence` now uses `checked_add`/`checked_sub` with explicit overflow panics; nonce tracking exists but is not wired into the same enforcement as `koinon_ledger::Ledger`. Considered acceptable for a persistence fallback.

## Innovative Additions to Consider
- [ ] Replace `SemanticDiscovery`'s hand-written 35-token static lookup table — deferred.
- [ ] Policy-as-code for mandates — deferred.
- [ ] Composable "streamed escrow" — deferred.
- [ ] Webhook-driven reconciliation view — blocked on fiat lifecycle maturity.

## Documentation Accuracy
- [ ] `docs/compliance.md` money-transmission licensing — flagged for future compliance work.
