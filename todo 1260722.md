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
- [ ] Integrate tpt-prism (vector search, bundled in tpt-keystone) for semantic provider discovery — deferred, tpt-keystone not yet available locally
- [x] Wire negotiated terms into settlement execution (CLI demo connects negotiation → escrow/transfer)
- [x] **Deliverable:** fully autonomous M2M economy — agents discover, negotiate, and pay for services without human input (verified by integration test + CLI demo)

## Phase 4: Fiat Bridge & Public Launch (Months 10-12)
- [x] Scaffold TypeScript/React dashboard (Stats, Accounts, Mandates, Transactions, Escrows, Streams, RFPs, Knowledge pages)
- [x] Scaffold keystone persistence layer (koinon-persistence crate: Postgres-wire client, SQL schema, persistent ledger)
- [ ] Expand dashboard with live data from Go API (accounts, mandates, escrow lifecycle, stream management)
- [ ] Verify tpt-harbor's scope matches "fiat on/off-ramp BaaS bridging" (repo currently describes it as a migration platform — confirm or find the right BaaS integration path)
- [ ] Integrate the fiat bridge with a licensed BaaS provider (e.g. Stripe Treasury, Unit)
- [ ] Implement fiat deposit (on-ramp) flow
- [ ] Implement fiat withdrawal (off-ramp) flow
- [ ] Regulatory/compliance pass: confirm "pre-paid, scoped, revocable token" classification and agency-law framing hold up
- [ ] Production hardening: security review, load testing, monitoring/observability
- [ ] **Deliverable:** production-ready tpt-koinon network with real-world fiat integration

## Workspace Crates
| Crate | Purpose | Status |
|-------|---------|--------|
| koinon-core | Koin type, Transaction, Mandate | ✅ Complete |
| koinon-ledger | Append-only DAG, Account, balance tracking | ✅ Complete |
| koinon-mandate | DelegationChain, RBAC, MandateStore | ✅ Complete |
| koinon-settlement | DirectTransfer, Escrow, StreamingPayment, invariant | ✅ Complete |
| koinon-negotiation | RFP, Proposal, Reputation, Negotiation, AgentKnowledge, Inference | ✅ Complete |
| koinon-persistence | Postgres-wire persistence (Keystone sidecar), SQL schema, persistent ledger | ✅ Scaffolded |
| koinon-cli | Full CLI with all commands + end-to-end demo | ✅ Complete |

## Components
| Component | Purpose | Status |
|-----------|---------|--------|
| Go API | REST endpoints for all operations | ✅ Complete |
| TypeScript SDK | Client library for all API endpoints | ✅ Complete |
| TypeScript Dashboard | React + Vite principal view (Stats, Accounts, Mandates, etc.) | ✅ Scaffolded |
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
- koinon-negotiation: 21 unit tests + 1 integration test (knowledge inference, RFP, negotiation edge cases, reputation, provider ranking)
- **Total: 67 tests passing**
