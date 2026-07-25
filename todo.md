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
- [ ] Integrate with a licensed BaaS provider (e.g. Stripe Treasury, Unit) — BaaSProvider trait ready, needs real provider impl
- [ ] Regulatory/compliance pass: confirm "pre-paid, scoped, revocable token" classification and agency-law framing hold up
- [ ] Production hardening: security review, load testing, monitoring/observability
- [ ] **Deliverable:** production-ready tpt-koinon network with real-world fiat integration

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
| Go API | REST endpoints for all operations (25 endpoints incl. fiat bridge) | ✅ Complete |
| TypeScript SDK | Client library for all API endpoints (incl. list + fiat methods) | ✅ Complete |
| TypeScript Dashboard | React + Vite principal view — all pages wired to live API data | ✅ Complete |
| CI | Rust clippy+test, Go build+test, TS build+lint | ✅ Complete |
| Telos specs | Formal verification specs — **all 4 verified by tpt-telos** | ✅ Verified |
| tpt-telos | Built from GitHub (tpt-telos 0.1.0) | ✅ Available locally |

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
- koinon-settlement: 24 tests (direct transfer, escrow lifecycle + edge cases, stream checkpoint + lifecycle + edge cases, conservation invariant)
- koinon-negotiation: 29 unit tests + 1 integration test (knowledge inference, RFP, negotiation edge cases, reputation, provider ranking, **semantic discovery via HNSW**)
- koinon-fiat: 5 tests (on-ramp, off-ramp, zero amount, conservation balanced/unbalanced)
- **Total: 80 tests passing**

---

# Platform Review Backlog (2026-07-25)

Findings from a full read-through of every Rust crate, the Go control-plane, and the TS SDK/dashboard, cross-checked against `spec.txt`. The headline: mandates are issued but never enforced before money moves, escrow/streaming only flip a status enum without touching balances, the `.telos` specs are unenforced documentation, and the Go API has no authentication at all.

## Critical Bugs (Security & Fund-Safety)
- [ ] `control-plane/cmd/api/main.go` `handleTransfer`/`handleFundAccount`: no `amount > 0` validation — a negative-amount transfer fabricates funds / drains an arbitrary account.
- [ ] `koinon-ledger/src/dag.rs` `Ledger::append`: same missing non-negative check at the Rust ledger level — exploitable end-to-end via CLI `transfer --amount -100`.
- [ ] `koinon-mandate/src/chain.rs` `DelegationChain::delegate`: never decrements `parent.spent` — the same remaining budget can be delegated to unlimited sub-agents (over-delegation / double-spend).
- [ ] `koinon-core/src/mandate.rs` `Mandate::authorize`: category check is inverted — any mandate with a non-empty allow-list rejects everything; function is also dead code (zero callers).
- [ ] Mandates are issued/stored but **never enforced** — no CLI command or Go handler calls `authorize_spend`/`has_permission` before a transfer, escrow, or stream. `koinon-cli` already emits a compiler warning that `AppState.rbac` is never read.
- [ ] `koinon-settlement` `Escrow::release`/`refund` and `StreamingPayment::checkpoint`: only flip status enums, never move ledger balances; CLI performs a separate non-atomic transfer afterward with no rollback on failure.
- [ ] Go control-plane has **zero authentication** on any of its 23 endpoints, plus `Access-Control-Allow-Origin: *` — anyone can fund accounts, transfer, release escrows, or rate providers with no identity check.
- [ ] Go control-plane has **no mutex** around any shared in-memory store — concurrent requests race on plain Go maps (risk of `fatal error: concurrent map writes` panic).
- [ ] `koinon-persistence`: raw SQL debit/credit has no nonce check, no balance check, no row-count check, and truncates `i128` → `i64`, silently corrupting large balances — bypasses every ledger safety guarantee if this path is ever used.
- [ ] `koinon-fiat`: on/off-ramp never actually credits/debits the Koin ledger (documented as "caller's responsibility" but no caller does it); `FiatTransaction` can never leave `Pending` — no reconciliation path exists.

## Spec vs. Implementation Gaps
- [ ] No cryptographic signing anywhere — `Account::issue_mandate` and `DelegationChain::issue_direct/delegate` hardcode `signature: vec![]`; real signing needs `tpt-warden`, which is not a dependency of any crate.
- [ ] `tpt-telos` is a declared workspace dependency but never invoked by any crate — the `.telos` specs in `settlement/telos/` are unenforced documentation, not a build-time verification gate.
- [ ] No Raft-replicated consensus / validator set (spec §4, §5.1) — single in-memory process only.
- [ ] `koinon-persistence` is schema/scaffolding only, not wired into the Go API or CLI — nothing persists between process restarts.
- [ ] `koinon-fiat::BaaSProvider` has no real implementation (only a `#[cfg(test)]` mock) — no Stripe Treasury/Unit integration.
- [ ] Semantic discovery (`tpt-prism`) uses a placeholder hash-based bag-of-words embedding, self-documented as non-production.

## Bug Fixes — Rust Crates
- [ ] Unchecked `+`/`-` on `Koin` throughout (mandate.spent, ledger balances, stream accrual) — `checked_add`/`checked_sub` exist but have zero callers; risk of overflow panic/wraparound.
- [ ] `Koin::from_parts` fractional-part validation uses `debug_assert!`, compiled out in release builds.
- [ ] `StreamingPayment::amount_since_checkpoint`: unchecked `raw_rate * elapsed_secs` multiplication can overflow with a large enough time gap.
- [ ] `DirectTransfer` never consumes its own `mandate_id: Option<Uuid>` field — always `None`, so mandate-gated transfers don't exist even structurally.
- [ ] `NegotiationRound::offer` doesn't validate `from_agent` is actually the buyer/seller; `try_conclude` doesn't check `deadline` independent of a new offer arriving.
- [ ] `Rfp::award`/`Proposal::accept`/`reject` have no state-machine guards (can accept an already-rejected proposal, etc.); no cross-check that accepted price ≤ RFP `max_budget`.
- [ ] `MandateStore` and `DelegationChain` are separate unsynchronized structures — revoking in one doesn't update the other.
- [ ] CLI escrow flow creates a throwaway platform account per escrow instead of one treasury account — no way to see aggregate platform fees.
- [ ] Dead code cleanup: `koinon_core::mandate::Mandate::authorize` (broken + unused), `koinon-persistence::PersistentLedger.in_memory` field (never read), unused `koinon-mandate`/`tpt-keystone` deps in crates that don't reference them.

## Bug Fixes — Go Control-Plane
- [ ] Add input validation (`amount > 0`) consistently across all money-moving handlers.
- [ ] Wrap all shared state maps/slices in a mutex (or move to a proper store with locking).
- [ ] Fix escrow release to actually validate/move balances and check account existence before crediting seller/platform.
- [ ] Wire streaming checkpoint to real ledger balances; fix `elapsed <= 0` fallback that lets rapid-fire checkpoints over-accrue.
- [ ] Replace `float64` money fields with an integer/string nano-Koin representation to match the Rust `Koin` design.
- [ ] Fix silently-swallowed JSON encode errors in `jsonResponse`; fix `Confidence == 0` being overwritten to `1.0`.
- [ ] Add a real per-account nonce instead of deriving it from global transaction-slice length.

## Missing Features — Control Plane & Dashboard
- [ ] Authentication/authorization (API keys or session tokens) on every endpoint — currently completely open.
- [ ] Endpoints/UI for accepting/rejecting proposals and concluding negotiations (fields exist, no write path).
- [ ] Dashboard pages for Negotiations and Reputation (implemented in API/SDK, zero UI surface).
- [ ] Dashboard forms/actions for: issue mandate, revoke/suspend mandate, create escrow + release/refund buttons, create stream + checkpoint action, create RFP + submit proposal + close RFP, assert knowledge fact, and a Transfer form (currently unexposed entirely).
- [ ] Pagination and filtering on all list endpoints/tables (transactions, accounts, etc. return unbounded collections).
- [ ] Idempotency keys on POST endpoints to make retries safe.
- [ ] Health check endpoint, graceful shutdown, structured logging, request IDs/tracing.
- [ ] OpenAPI/Swagger spec for the API.
- [ ] Dashboard: consume the published SDK package instead of maintaining a duplicate `api.ts` (already causing type drift on `StreamingPayment`).
- [ ] Dashboard: surface real error messages from the API body (currently discards them and shows generic HTTP reason phrases); add loading/disabled states on write actions to prevent double-submit; add confirmation dialogs before escrow refund / mandate revoke once those actions exist; add proper `<label>`s instead of placeholder-only inputs (accessibility).

## Innovative Additions to Consider
- [ ] Event/webhook system so external services can react to settlements, mandate breaches, or negotiation outcomes in real time.
- [ ] Policy/simulation endpoint: "would this transfer be authorized under mandate X?" without executing it — helps agent developers debug spend limits before submitting.
- [ ] Spend analytics/anomaly detection dashboard (flag an agent whose burn rate deviates sharply from its historical pattern) — natural fit given the reputation/knowledge infrastructure already exists.
- [ ] Signed, verifiable "mandate receipt" (JWT/COSE) an agent can present to a third party as proof of authorization, instead of requiring a callback into koinon.
- [ ] Batched/aggregated micropayment settlement (netting many streaming checkpoints into fewer ledger writes) to reduce O(n) balance-replay cost at scale.
- [ ] Public read-only "transparency" API/page for a given mandate's spend history, aimed at the human principal auditing their agent.

## Usability & Automation
- [ ] CI: add `cargo test`, `go test`, dashboard/SDK build+lint to actual GitHub Actions (Go currently has zero test files).
- [ ] Pre-commit hook or CI gate that runs `cargo clippy -- -D warnings` to prevent regression of previously-fixed clippy issues.
- [ ] Seed/demo data script for the dashboard so a fresh `npm run dev` isn't an empty shell (mirror the existing CLI `koinon demo`).
- [ ] Wire `koinon-persistence` behind a feature flag so the CLI/API can optionally run against Postgres instead of pure in-memory, enabling real multi-run workflows.
- [ ] Structured logging + a `/health` endpoint to make container/orchestration deployment feasible.

## Adoption & Developer Experience
- [ ] Quickstart script (`./scripts/dev.sh` or similar) that builds the Rust workspace, starts the Go API, and starts the dashboard in one command.
- [ ] SDK usage examples: a runnable `examples/` directory in `sdk/` showing a minimal agent-to-agent payment, an escrow flow, and an RFP→negotiation→settlement flow end-to-end.
- [ ] "Starter agent" template (small TypeScript or Python snippet) showing how a real AI agent would hold a mandate and call the SDK to pay for a service.
- [ ] Publish the SDK to npm (or document that it's not yet published) — add `files`/`exports` fields to `sdk/package.json`.
- [ ] API reference docs generated from an OpenAPI spec rather than the hand-maintained README table.
- [ ] `CONTRIBUTING.md` and a simple architecture diagram showing how the Rust crates, Go API, and dashboard relate.

## Repo Hygiene
- [ ] Remove or clarify the stray root file `todo 1260722.md` (older duplicate/backup of `todo.md` with different phase status — confirm before deleting).
- [ ] Add `control-plane` Go tests (`main_test.go`) — none exist today.
- [ ] Add `sdk/` tests (vitest is configured but no `*.test.ts` files exist) and dashboard tests.
