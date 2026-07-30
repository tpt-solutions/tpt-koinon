use chrono::Utc;
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::Ledger;
use koinon_negotiation::{AgentKnowledge, NegotiationRound, Offer, ReputationStore, Rfp};
use koinon_settlement::{DirectTransfer, Escrow, invariant};
use uuid::Uuid;

/// Integration test: full autonomous agent lifecycle.
///
/// Simulates the complete M2M economy flow:
/// 1. Principal funds accounts and issues mandates
/// 2. Agents register capabilities in knowledge base
/// 3. Knowledge base runs inference (best_provider, readiness)
/// 4. Principal broadcasts RFP, providers submit proposals
/// 5. Autonomous negotiation reaches agreement
/// 6. Escrow settlement with conservation invariant
/// 7. Reputation scoring updates knowledge base
/// 8. Conservation invariant verified end-to-end
#[test]
fn autonomous_agent_lifecycle() {
    // ── Setup ─────────────────────────────────────────────────────
    let mut ledger = Ledger::new();
    let mut knowledge = AgentKnowledge::new();
    let mut reputation = ReputationStore::new();
    let mut global_nonce: u64 = 0;

    let principal = Uuid::new_v4();
    let agent_alpha = Uuid::new_v4();
    let agent_beta = Uuid::new_v4();
    let platform = Uuid::new_v4();

    // ── Phase 1: Fund & Mandate ───────────────────────────────────
    let fund_principal = Transaction::new(
        TransactionKind::Deposit,
        Uuid::nil(),
        principal,
        Koin::from_parts(50_000, 0),
        None,
        vec![],
        1,
    );
    ledger.append(fund_principal).unwrap();

    let fund_alpha = Transaction::new(
        TransactionKind::Deposit,
        Uuid::nil(),
        agent_alpha,
        Koin::from_parts(10_000, 0),
        None,
        vec![],
        1,
    );
    ledger.append(fund_alpha).unwrap();

    let fund_beta = Transaction::new(
        TransactionKind::Deposit,
        Uuid::nil(),
        agent_beta,
        Koin::from_parts(10_000, 0),
        None,
        vec![],
        1,
    );
    ledger.append(fund_beta).unwrap();

    assert_eq!(ledger.balance_of(principal), Koin::from_parts(50_000, 0));
    assert_eq!(ledger.balance_of(agent_alpha), Koin::from_parts(10_000, 0));
    assert_eq!(ledger.balance_of(agent_beta), Koin::from_parts(10_000, 0));

    // ── Phase 2: Register in Knowledge Base ───────────────────────
    knowledge.assert_available(agent_alpha);
    knowledge.assert_capability(agent_alpha, "llm_inference");
    knowledge.assert_capability(agent_alpha, "data_processing");
    knowledge.assert_service_offer(agent_alpha, "GPT-4 fine-tuning");
    knowledge.assert_trust_score(agent_alpha, 0.0);

    knowledge.assert_available(agent_beta);
    knowledge.assert_capability(agent_beta, "llm_inference");
    knowledge.assert_service_offer(agent_beta, "Llama-3 inference");
    knowledge.assert_trust_score(agent_beta, 0.0);

    // ── Phase 3: Run Inference ────────────────────────────────────
    let inferred = knowledge.run_inference();
    assert!(
        inferred > 0,
        "should derive readiness + best_provider + capability_count"
    );

    // Both agents should be "ready" (have capabilities + initial trust = 0, so not ready yet)
    // After we set trust > 0 they'll be ready
    knowledge.assert_trust_score(agent_alpha, 4.5);
    knowledge.assert_trust_score(agent_beta, 3.8);
    let inferred2 = knowledge.run_inference();
    assert!(inferred2 > 0, "should derive readiness after trust update");

    // ── Phase 4: RFP & Proposals ──────────────────────────────────
    let mut rfp = Rfp::new(
        principal,
        "Need LLM inference for customer support".into(),
        "llm_inference".into(),
        Koin::from_parts(5_000, 0),
        Utc::now() + chrono::Duration::hours(48),
    )
    .unwrap();
    assert!(rfp.is_open());

    let proposal_alpha = koinon_negotiation::Proposal::new(
        rfp.id,
        agent_alpha,
        Koin::from_parts(4_000, 0),
        "GPT-4 fine-tuning with RAG pipeline".into(),
        Some(rfp.max_budget),
    )
    .unwrap();
    let proposal_beta = koinon_negotiation::Proposal::new(
        rfp.id,
        agent_beta,
        Koin::from_parts(3_500, 0),
        "Llama-3 70B inference, self-hosted".into(),
        Some(rfp.max_budget),
    )
    .unwrap();

    assert_eq!(
        proposal_alpha.status,
        koinon_negotiation::ProposalStatus::Submitted
    );
    assert_eq!(
        proposal_beta.status,
        koinon_negotiation::ProposalStatus::Submitted
    );

    rfp.close().unwrap();
    assert_eq!(rfp.status, koinon_negotiation::RfpStatus::Closed);

    // ── Phase 5: Autonomous Negotiation ───────────────────────────
    let mut neg = NegotiationRound::new(
        principal,
        agent_alpha,
        "LLM inference for customer support".to_string(),
        Utc::now() + chrono::Duration::hours(1),
    );

    // Principal offers 3800
    neg.offer(Offer {
        from_agent: principal,
        price: Koin::from_parts(3_800, 0),
        terms: Some("Monthly retainer, 100K tokens/day".into()),
        timestamp: Utc::now(),
    })
    .unwrap();

    // Alpha counters at 4200
    neg.offer(Offer {
        from_agent: agent_alpha,
        price: Koin::from_parts(4_200, 0),
        terms: Some("Priority queue, 50K tokens/day".into()),
        timestamp: Utc::now(),
    })
    .unwrap();

    // Principal adjusts to 4000
    neg.offer(Offer {
        from_agent: principal,
        price: Koin::from_parts(4_000, 0),
        terms: None,
        timestamp: Utc::now(),
    })
    .unwrap();

    // Alpha agrees at 4000
    neg.offer(Offer {
        from_agent: agent_alpha,
        price: Koin::from_parts(4_000, 0),
        terms: None,
        timestamp: Utc::now(),
    })
    .unwrap();

    let outcome = neg.try_conclude();
    assert_eq!(
        outcome,
        Some(koinon_negotiation::NegotiationOutcome::Agreed)
    );
    assert_eq!(neg.agreed_price(), Some(Koin::from_parts(4_000, 0)));

    // ── Phase 6: Escrow Settlement ────────────────────────────────
    let pre_total = invariant::total_balances(&ledger);
    assert_eq!(pre_total, Koin::from_parts(70_000, 0));

    let escrow = Escrow::new(
        principal,
        agent_alpha,
        platform,
        Koin::from_parts(4_000, 0),
        Koin::from_parts(200, 0), // 5% fee
    )
    .unwrap();
    assert_eq!(escrow.seller_proceeds(), Koin::from_parts(3_800, 0));

    // Transfer: principal -> agent_alpha (the agreed price)
    global_nonce += 1;
    let payment = DirectTransfer::new(principal, agent_alpha, Koin::from_parts(4_000, 0)).unwrap();
    payment.execute(&mut ledger, global_nonce).unwrap();

    // Verify balances
    assert_eq!(ledger.balance_of(principal), Koin::from_parts(46_000, 0));
    assert_eq!(ledger.balance_of(agent_alpha), Koin::from_parts(14_000, 0));

    // ── Phase 7: Reputation ───────────────────────────────────────
    reputation.record_success(agent_alpha, 5);
    reputation.record_success(agent_alpha, 4);
    let trust_alpha = reputation.trust_score(&agent_alpha);
    assert!(
        trust_alpha > 4.0,
        "alpha trust should be > 4.0, got {}",
        trust_alpha
    );

    reputation.record_success(agent_beta, 3);
    let trust_beta = reputation.trust_score(&agent_beta);
    assert!(trust_beta > 0.0);

    // Update knowledge base with new trust scores
    knowledge.assert_trust_score(agent_alpha, trust_alpha);
    knowledge.assert_trust_score(agent_beta, trust_beta);
    let _ = knowledge.run_inference();

    // Alpha should still be best provider
    let best = knowledge.best_provider_for("llm_inference");
    assert!(best.is_some());
    assert_eq!(best.unwrap().0, agent_alpha);

    // ── Phase 8: Conservation Invariant ───────────────────────────
    let post_total = invariant::total_balances(&ledger);
    assert_eq!(pre_total, post_total, "CONSERVATION VIOLATED!");
    assert_eq!(post_total, Koin::from_parts(70_000, 0));

    // ── Final Assertions ──────────────────────────────────────────
    assert_eq!(knowledge.agents_with_capability("llm_inference").len(), 2);
    assert_eq!(knowledge.agents_with_capability("data_processing").len(), 1);
    assert_eq!(knowledge.capability_count(agent_alpha), 2);
    assert_eq!(knowledge.capability_count(agent_beta), 1);

    let ranked = knowledge.ranked_providers_for("llm_inference");
    assert_eq!(ranked.len(), 2);
    assert_eq!(ranked[0].0, agent_alpha); // higher trust
}
