use anyhow::Result;
use clap::{Parser, Subcommand};
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::{Account, Ledger};
use koinon_mandate::{DelegationChain, MandateStore};
use koinon_negotiation::{AgentKnowledge, NegotiationRound, Offer, Proposal, ReputationStore, Rfp};
use koinon_settlement::{DirectTransfer, Escrow, StreamingPayment};
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "koinon",
    version,
    about = "tpt-koinon — payments for the AI agent economy"
)]
struct Cli {
    /// Optional Postgres database URL for persistence
    #[arg(short = 'p', long = "persist", env = "DATABASE_URL")]
    persist: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new account
    CreateAccount,
    /// Fund an account with Koins
    Fund {
        #[arg(short, long)]
        account: Uuid,
        #[arg(short, long)]
        amount: String,
    },
    /// Show account balance
    Balance {
        #[arg(short, long)]
        account: Uuid,
    },
    /// Transfer Koins between accounts
    Transfer {
        #[arg(short, long)]
        from: Uuid,
        #[arg(short, long)]
        to: Uuid,
        #[arg(short, long)]
        amount: String,
    },
    /// Issue a spending mandate to an agent
    IssueMandate {
        #[arg(short, long)]
        principal: Uuid,
        #[arg(short, long)]
        agent: Uuid,
        #[arg(short, long)]
        limit: String,
    },
    /// Delegate a mandate to a sub-agent
    Delegate {
        #[arg(short = 'p', long)]
        parent_mandate: Uuid,
        #[arg(short, long)]
        agent: Uuid,
        #[arg(short, long)]
        limit: String,
    },
    /// Revoke a mandate
    RevokeMandate {
        #[arg(short, long)]
        mandate: Uuid,
    },
    /// Create an escrow payment (deducts from buyer, holds in escrow)
    Escrow {
        #[arg(short, long)]
        buyer: Uuid,
        #[arg(short, long)]
        seller: Uuid,
        #[arg(short, long)]
        price: String,
        #[arg(short, long)]
        fee: String,
    },
    /// Release escrow to seller (transfers to seller + platform fee)
    ReleaseEscrow {
        #[arg(short, long)]
        escrow_id: Uuid,
    },
    /// Refund escrow back to buyer
    RefundEscrow {
        #[arg(short, long)]
        escrow_id: Uuid,
    },
    /// Start a streaming payment
    Stream {
        #[arg(short, long)]
        payer: Uuid,
        #[arg(short, long)]
        payee: Uuid,
        #[arg(short, long)]
        rate: String,
        #[arg(short, long)]
        max: String,
    },
    /// Checkpoint a streaming payment (transfers accumulated amount)
    CheckpointStream {
        #[arg(short, long)]
        stream_id: Uuid,
    },
    /// Pause a streaming payment
    PauseStream {
        #[arg(short, long)]
        stream_id: Uuid,
    },
    /// Resume a paused streaming payment
    ResumeStream {
        #[arg(short, long)]
        stream_id: Uuid,
    },
    /// Terminate a streaming payment early
    TerminateStream {
        #[arg(short, long)]
        stream_id: Uuid,
    },
    /// Create an RFP
    CreateRfp {
        #[arg(short, long)]
        requester: Uuid,
        #[arg(short, long)]
        description: String,
        #[arg(short, long)]
        category: String,
        #[arg(short, long)]
        budget: String,
    },
    /// Submit a proposal to an RFP
    SubmitProposal {
        #[arg(short, long)]
        rfp: Uuid,
        #[arg(short, long)]
        provider: Uuid,
        #[arg(short, long)]
        price: String,
        #[arg(short, long)]
        description: String,
    },
    /// Run autonomous negotiation between two agents
    Negotiate {
        #[arg(short, long)]
        buyer: Uuid,
        #[arg(short, long)]
        seller: Uuid,
        #[arg(short, long)]
        service: String,
        #[arg(short, long)]
        buyer_offer: String,
        #[arg(short, long)]
        seller_offer: String,
    },
    /// Register an agent in the knowledge base
    RegisterAgent {
        #[arg(short, long)]
        agent: Uuid,
        #[arg(short, long, num_args = 1..)]
        capabilities: Vec<String>,
    },
    /// Find ranked providers for a capability
    FindProviders {
        #[arg(short, long)]
        capability: String,
    },
    /// Rate a provider (1-5 stars)
    RateProvider {
        #[arg(short, long)]
        provider: Uuid,
        #[arg(short, long)]
        rating: u32,
    },
    /// Show provider reputation
    Reputation {
        #[arg(short, long)]
        provider: Uuid,
    },
    /// Show ledger stats
    Stats,
    /// Run end-to-end demo: mandate → negotiation → escrow → settlement → conservation
    Demo,
}

struct AppState {
    ledger: Ledger,
    accounts: Vec<Account>,
    mandate_store: MandateStore,
    chain: DelegationChain,
    reputation: ReputationStore,
    knowledge: AgentKnowledge,
    next_nonce: u64,
    /// Per-account nonces (nonce is tracked per sender in the ledger).
    account_nonces: std::collections::HashMap<Uuid, u64>,
    /// Active escrows indexed by ID.
    escrows: std::collections::HashMap<Uuid, Escrow>,
    /// Active streaming payments indexed by ID.
    streams: std::collections::HashMap<Uuid, StreamingPayment>,
    /// Shared treasury account for escrow fees.
    treasury_id: Uuid,
}

impl AppState {
    fn new() -> Self {
        let treasury_id = Uuid::new_v4();
        Self {
            ledger: Ledger::new(),
            accounts: Vec::new(),
            mandate_store: MandateStore::new(),
            chain: DelegationChain::new(Uuid::nil()),
            reputation: ReputationStore::new(),
            knowledge: AgentKnowledge::new(),
            next_nonce: 1,
            account_nonces: std::collections::HashMap::new(),
            escrows: std::collections::HashMap::new(),
            streams: std::collections::HashMap::new(),
            treasury_id,
        }
    }

    fn create_account(&mut self) -> Uuid {
        let acct = Account::new(Uuid::new_v4());
        let id = acct.id;
        self.accounts.push(acct);
        id
    }

    fn nonce(&mut self) -> u64 {
        let n = self.next_nonce;
        self.next_nonce += 1;
        n
    }

    fn fund_account(&mut self, account: Uuid, amount: Koin) -> Result<()> {
        let tx = Transaction::new(
            TransactionKind::Deposit,
            Uuid::nil(),
            account,
            amount,
            None,
            vec![],
            self.nonce(),
        );
        self.ledger.append(tx)?;
        Ok(())
    }

    /// Transfer between two accounts on the ledger.
    /// Enforces mandate budget if the sender is an agent under a mandate.
    /// When a mandate exists, funds come from the principal's account, not the agent's.
    /// Nonce and mandate state are only committed AFTER a successful ledger execution.
    fn transfer(&mut self, from: Uuid, to: Uuid, amount: Koin) -> Result<Uuid> {
        // Snapshot mandate info to avoid borrow conflicts
        let mandate_info: Option<(Uuid, Uuid)> = {
            let active = self.mandate_store.active_for_agent(from);
            active.first().map(|m| (m.id, m.principal_id))
        };

        let effective_from = if let Some((mid, principal_id)) = mandate_info {
            // Pre-check: verify budget without borrowing mutably
            let remaining = self.mandate_store.get(&mid).map(|m| m.remaining_budget()).unwrap_or(Koin::ZERO);
            if remaining < amount {
                anyhow::bail!(
                    "mandate {} insufficient budget: requested {}, available {}",
                    mid, amount, remaining
                );
            }
            principal_id
        } else {
            from
        };

        let next_nonce = self.account_nonces.get(&effective_from).copied().unwrap_or(0) + 1;
        let payment = DirectTransfer::new(effective_from, to, amount)?;
        let tx_id = payment.execute(&mut self.ledger, next_nonce)?;

        // Commit state changes only on success
        self.account_nonces.insert(effective_from, next_nonce);
        if let Some((mid, _)) = mandate_info {
            self.mandate_store.authorize_spend(&mid, amount)?;
        }

        Ok(tx_id)
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();
    let mut state = AppState::new();

    if let Some(db_url) = &cli.persist {
        tracing::info!(db_url = %db_url, "persistence configured (Postgres)");
        // Future: connect to koinon-persistence::PersistentLedger
    } else {
        tracing::info!("running in-memory mode (no persistence)");
    }

    match cli.command {
        Commands::CreateAccount => {
            let id = state.create_account();
            println!("{}", id);
        }
        Commands::Fund { account, amount } => {
            let koin = Koin::from_decimal(&amount)?;
            state.fund_account(account, koin)?;
            println!(
                "Funded {} with {}",
                account,
                state.ledger.balance_of(account)
            );
        }
        Commands::Balance { account } => {
            let balance = state.ledger.balance_of(account);
            println!("Account {}: {}", account, balance);
        }
        Commands::Transfer { from, to, amount } => {
            let koin = Koin::from_decimal(&amount)?;
            let tx_id = state.transfer(from, to, koin)?;
            println!(
                "Transferred {} from {} to {} (tx: {})",
                koin, from, to, tx_id
            );
        }
        Commands::IssueMandate {
            principal,
            agent,
            limit,
        } => {
            let koin = Koin::from_decimal(&limit)?;
            if state.chain.principal_id == Uuid::nil() || state.chain.principal_id != principal {
                state.chain = DelegationChain::new(principal);
            }
            let mandate = state.chain.issue_direct(agent, koin, vec![], None, None);
            state.mandate_store.insert(mandate.clone());
            println!(
                "Issued mandate {} to agent {} (limit: {})",
                mandate.id, agent, koin
            );
        }
        Commands::Delegate {
            parent_mandate,
            agent,
            limit,
        } => {
            let koin = Koin::from_decimal(&limit)?;
            let sub = state
                .chain
                .delegate(parent_mandate, agent, koin, vec![], None, None)?;
            state.mandate_store.insert(sub.clone());
            println!(
                "Delegated sub-mandate {} to agent {} (limit: {})",
                sub.id, agent, koin
            );
        }
        Commands::RevokeMandate { mandate } => {
            state.mandate_store.revoke(&mandate);
            println!("Revoked mandate {}", mandate);
        }
        Commands::Escrow {
            buyer,
            seller,
            price,
            fee,
        } => {
            let price_koin = Koin::from_decimal(&price)?;
            let fee_koin = Koin::from_decimal(&fee)?;
            let platform = state.treasury_id;
            let mut escrow = Escrow::new(buyer, seller, platform, price_koin, fee_koin)?;

            // Lock escrow — atomic deduction from buyer into escrow pool
            escrow.lock(&mut state.ledger, &mut state.account_nonces)?;

            state.escrows.insert(escrow.id, escrow.clone());
            println!(
                "Created escrow {} (buyer: {}, seller: {}, price: {}, fee: {}, seller proceeds: {})",
                escrow.id,
                buyer,
                seller,
                price_koin,
                fee_koin,
                escrow.seller_proceeds()
            );
            println!("  Escrow ID: {}", escrow.id);
        }
        Commands::ReleaseEscrow { escrow_id } => {
            let (seller, platform, seller_proceeds, fee) = {
                let escrow = state
                    .escrows
                    .get_mut(&escrow_id)
                    .ok_or_else(|| anyhow::anyhow!("Escrow {} not found", escrow_id))?;

                if escrow.state != koinon_settlement::EscrowState::Pending {
                    anyhow::bail!(
                        "Escrow is not in Pending state (current: {:?})",
                        escrow.state
                    );
                }

                let seller = escrow.seller_id;
                let platform = escrow.platform_account_id;
                let seller_proceeds = escrow.seller_proceeds();
                let fee = escrow.platform_fee;

                // Release escrow — this atomically moves funds on the ledger
                escrow.release(&mut state.ledger, &mut state.account_nonces)?;

                (seller, platform, seller_proceeds, fee)
            };
            println!(
                "Released escrow {} → seller {} received {}, platform {} retained {}",
                escrow_id, seller, seller_proceeds, platform, fee
            );
        }
        Commands::RefundEscrow { escrow_id } => {
            let (buyer, price) = {
                let escrow = state
                    .escrows
                    .get_mut(&escrow_id)
                    .ok_or_else(|| anyhow::anyhow!("Escrow {} not found", escrow_id))?;

                if escrow.state != koinon_settlement::EscrowState::Pending {
                    anyhow::bail!(
                        "Escrow is not in Pending state (current: {:?})",
                        escrow.state
                    );
                }

                let buyer = escrow.buyer_id;
                let price = escrow.price;

                // Refund escrow — this atomically moves funds on the ledger
                escrow.refund(&mut state.ledger, &mut state.account_nonces)?;

                (buyer, price)
            };
            println!(
                "Refunded escrow {} → buyer {} received {}",
                escrow_id, buyer, price
            );
        }
        Commands::Stream {
            payer,
            payee,
            rate,
            max,
        } => {
            let rate_koin = Koin::from_decimal(&rate)?;
            let max_koin = Koin::from_decimal(&max)?;
            let stream = StreamingPayment::new(payer, payee, rate_koin, max_koin)?;
            state.streams.insert(stream.id, stream.clone());
            println!(
                "Started streaming payment {} (payer: {}, payee: {}, rate: {}/s, max: {})",
                stream.id, payer, payee, rate_koin, max_koin
            );
            println!("  Stream ID: {}", stream.id);
        }
        Commands::CheckpointStream { stream_id } => {
            let amount = {
                let stream = state
                    .streams
                    .get_mut(&stream_id)
                    .ok_or_else(|| anyhow::anyhow!("Stream {} not found", stream_id))?;
                let now = chrono::Utc::now();
                stream.checkpoint_and_transfer(now, &mut state.ledger, &mut state.account_nonces)?
            };

            if amount.is_zero() {
                println!("No amount accrued since last checkpoint");
            } else {
                let stream = state.streams.get(&stream_id).unwrap();
                println!(
                    "Stream {} checkpointed: {} transferred (total streamed: {}, state: {:?})",
                    stream_id, amount, stream.total_streamed, stream.state
                );
            }
        }
        Commands::PauseStream { stream_id } => {
            let stream = state
                .streams
                .get_mut(&stream_id)
                .ok_or_else(|| anyhow::anyhow!("Stream {} not found", stream_id))?;
            stream.pause()?;
            println!("Stream {} paused", stream_id);
        }
        Commands::ResumeStream { stream_id } => {
            let stream = state
                .streams
                .get_mut(&stream_id)
                .ok_or_else(|| anyhow::anyhow!("Stream {} not found", stream_id))?;
            stream.resume(chrono::Utc::now())?;
            println!("Stream {} resumed", stream_id);
        }
        Commands::TerminateStream { stream_id } => {
            let amount = {
                let stream = state
                    .streams
                    .get_mut(&stream_id)
                    .ok_or_else(|| anyhow::anyhow!("Stream {} not found", stream_id))?;
                let now = chrono::Utc::now();
                let amount =
                    stream.checkpoint_and_transfer(now, &mut state.ledger, &mut state.account_nonces)?;
                stream.terminate(now)?;
                amount
            };
            let stream = state.streams.get(&stream_id).unwrap();
            println!(
                "Stream {} terminated (final transfer: {}, total streamed: {})",
                stream_id, amount, stream.total_streamed
            );
        }
        Commands::CreateRfp {
            requester,
            description,
            category,
            budget,
        } => {
            let budget_koin = Koin::from_decimal(&budget)?;
            let rfp = Rfp::new(
                requester,
                description,
                category,
                budget_koin,
                chrono::Utc::now() + chrono::Duration::hours(24),
            )?;
            println!("Created RFP {} (budget: {})", rfp.id, budget_koin);
        }
        Commands::SubmitProposal {
            rfp,
            provider,
            price,
            description,
        } => {
            let price_koin = Koin::from_decimal(&price)?;
            let proposal = Proposal::new(rfp, provider, price_koin, description, None)?;
            println!("Submitted proposal {} to RFP {}", proposal.id, rfp);
        }
        Commands::Negotiate {
            buyer,
            seller,
            service,
            buyer_offer,
            seller_offer,
        } => {
            let buyer_koin = Koin::from_decimal(&buyer_offer)?;
            let seller_koin = Koin::from_decimal(&seller_offer)?;

            let mut neg = NegotiationRound::new(
                buyer,
                seller,
                service,
                chrono::Utc::now() + chrono::Duration::hours(1),
            );

            neg.offer(Offer {
                from_agent: buyer,
                price: buyer_koin,
                terms: None,
                timestamp: chrono::Utc::now(),
            })?;
            neg.offer(Offer {
                from_agent: seller,
                price: seller_koin,
                terms: None,
                timestamp: chrono::Utc::now(),
            })?;

            if let Some(outcome) = neg.try_conclude() {
                println!("Negotiation concluded: {:?}", outcome);
                if let Some(price) = neg.agreed_price() {
                    println!("Agreed price: {}", price);
                }
            } else {
                println!("Negotiation ongoing (offers within 5% tolerance will auto-conclude)");
            }
        }
        Commands::RegisterAgent {
            agent,
            capabilities,
        } => {
            state.knowledge.assert_available(agent);
            state.knowledge.assert_trust_score(agent, 0.0);
            for cap in &capabilities {
                state.knowledge.assert_capability(agent, cap);
                state.knowledge.assert_service_offer(agent, cap);
            }
            println!(
                "Registered agent {} with {} capabilities (facts: {})",
                agent,
                capabilities.len(),
                state.knowledge.fact_count()
            );
        }
        Commands::FindProviders { capability } => {
            state.knowledge.run_inference();
            let ranked = state.knowledge.ranked_providers_for(&capability);
            if ranked.is_empty() {
                println!("No providers found for capability: {}", capability);
            } else {
                println!("Ranked providers for '{}':", capability);
                for (i, (id, score)) in ranked.iter().enumerate() {
                    println!("  {}. {} (trust: {:.2})", i + 1, id, score);
                }
            }
            if let Some((best_id, score)) = state.knowledge.best_provider_for(&capability) {
                println!("\nBest provider: {} (trust: {:.2})", best_id, score);
            }
        }
        Commands::RateProvider { provider, rating } => {
            state.reputation.record_success(provider, rating);
            let trust = state.reputation.trust_score(&provider);
            state.knowledge.assert_trust_score(provider, trust);
            println!(
                "Rated provider {} with {} stars (trust score: {:.1})",
                provider, rating, trust
            );
        }
        Commands::Reputation { provider } => {
            println!(
                "Provider {}: trust={:.1}, completed={}, disputes={}",
                provider,
                state.reputation.trust_score(&provider),
                state.reputation.completed_count(&provider),
                state.reputation.dispute_count(&provider),
            );
        }
        Commands::Stats => {
            println!("Transactions: {}", state.ledger.len());
            println!("Accounts: {}", state.accounts.len());
            println!("Mandates: {}", state.mandate_store.len());
            println!("Escrows: {}", state.escrows.len());
            println!("Streams: {}", state.streams.len());
            println!("Knowledge: {} facts", state.knowledge.fact_count());
            let inferred = state.knowledge.run_inference();
            println!("Inference: {} derived facts", inferred);
        }
        Commands::Demo => run_demo(&mut state)?,
    }

    Ok(())
}

fn run_demo(state: &mut AppState) -> Result<()> {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║       tpt-koinon End-to-End Demo                           ║");
    println!("║  Mandate → Negotiation → Escrow → Settlement → Conservation ║");
    println!("╚══════════════════════════════════════════════════════════════╝\n");

    // ── Phase 1: Setup ──────────────────────────────────────────────
    println!("── Phase 1: Account Setup & Mandate Issuance ──\n");

    let principal = state.create_account();
    let agent_compute = state.create_account();
    let agent_data = state.create_account();
    let platform = state.create_account();
    println!("Created accounts:");
    println!("  principal:   {}", principal);
    println!("  agent_compute: {}", agent_compute);
    println!("  agent_data:  {}", agent_data);
    println!("  platform:    {}", platform);

    // Fund principal
    state.fund_account(principal, Koin::from_parts(100_000, 0))?;
    println!("\nFunded principal: {}", state.ledger.balance_of(principal));

    // Issue mandate to compute agent
    state.chain = DelegationChain::new(principal);
    let mandate = state.chain.issue_direct(
        agent_compute,
        Koin::from_parts(20_000, 0),
        vec!["compute".into(), "llm_inference".into()],
        None,
        None,
    );
    state.mandate_store.insert(mandate.clone());
    println!(
        "\nIssued mandate {} to agent_compute (budget: {})",
        mandate.id, mandate.max_spend
    );

    // Delegate sub-mandate to data agent
    let sub = state.chain.delegate(
        mandate.id,
        agent_data,
        Koin::from_parts(5_000, 0),
        vec!["data".into()],
        None,
        None,
    )?;
    state.mandate_store.insert(sub.clone());
    println!(
        "Delegated sub-mandate {} to agent_data (budget: {})",
        sub.id, sub.max_spend
    );

    // Fund agents
    state.fund_account(agent_compute, Koin::from_parts(10_000, 0))?;
    state.fund_account(agent_data, Koin::from_parts(2_500, 0))?;
    println!("\nAgent balances:");
    println!(
        "  agent_compute: {}",
        state.ledger.balance_of(agent_compute)
    );
    println!("  agent_data:    {}", state.ledger.balance_of(agent_data));

    // ── Phase 2: Knowledge Base & Provider Discovery ────────────────
    println!("\n── Phase 2: Agent Discovery (tpt-eve Knowledge Base) ──\n");

    state.knowledge.assert_available(agent_compute);
    state
        .knowledge
        .assert_capability(agent_compute, "llm_inference");
    state
        .knowledge
        .assert_service_offer(agent_compute, "GPT-4 inference API");
    state.knowledge.assert_trust_score(agent_compute, 0.0);

    state.knowledge.assert_available(agent_data);
    state
        .knowledge
        .assert_capability(agent_data, "data_processing");
    state
        .knowledge
        .assert_service_offer(agent_data, "ETL pipeline");
    state.knowledge.assert_trust_score(agent_data, 0.0);

    println!(
        "Registered agents in knowledge base ({} facts)",
        state.knowledge.fact_count()
    );

    // Run inference — derive best_provider, readiness, capability counts
    let inferred = state.knowledge.run_inference();
    println!(
        "Inferred {} new facts (best_provider, readiness, capability_count)",
        inferred
    );

    let providers = state.knowledge.agents_with_capability("llm_inference");
    println!("Providers for 'llm_inference': {:?}", providers);

    if let Some((best_id, score)) = state.knowledge.best_provider_for("llm_inference") {
        println!(
            "Best provider for 'llm_inference': {} (trust: {:.2})",
            best_id, score
        );
    }

    // ── Phase 3: Autonomous Negotiation ────────────────────────────
    println!("\n── Phase 3: Autonomous Negotiation ──\n");

    let mut neg = NegotiationRound::new(
        agent_compute,
        agent_data,
        "Data preprocessing for LLM training".to_string(),
        chrono::Utc::now() + chrono::Duration::hours(1),
    );

    // agent_compute offers to buy data processing at 800 Koin
    neg.offer(Offer {
        from_agent: agent_compute,
        price: Koin::from_parts(800, 0),
        terms: Some("Batch processing, 24h SLA".into()),
        timestamp: chrono::Utc::now(),
    })?;
    println!("agent_compute offers 800 Koin for data processing");

    // agent_data counters at 900 Koin
    neg.offer(Offer {
        from_agent: agent_data,
        price: Koin::from_parts(900, 0),
        terms: Some("Priority queue, 12h SLA".into()),
        timestamp: chrono::Utc::now(),
    })?;
    println!("agent_data counters at 900 Koin");

    // agent_compute adjusts to 880 Koin
    neg.offer(Offer {
        from_agent: agent_compute,
        price: Koin::from_parts(880, 0),
        terms: None,
        timestamp: chrono::Utc::now(),
    })?;
    println!("agent_compute adjusts to 880 Koin");

    // agent_data agrees at 880 Koin
    neg.offer(Offer {
        from_agent: agent_data,
        price: Koin::from_parts(880, 0),
        terms: None,
        timestamp: chrono::Utc::now(),
    })?;
    println!("agent_data agrees at 880 Koin");

    let outcome = neg.try_conclude();
    println!("\nNegotiation outcome: {:?}", outcome);
    if let Some(price) = neg.agreed_price() {
        println!("Agreed price: {}", price);
    }

    // ── Phase 4: RFP & Proposal ────────────────────────────────────
    println!("\n── Phase 4: RFP Broadcast & Proposal ──\n");

    let mut rfp = Rfp::new(
        principal,
        "Need GPU compute for model fine-tuning".into(),
        "compute".into(),
        Koin::from_parts(5_000, 0),
        chrono::Utc::now() + chrono::Duration::hours(48),
    )?;
    println!("RFP {} created (budget: {})", rfp.id, rfp.max_budget);

    let proposal = Proposal::new(
        rfp.id,
        agent_compute,
        Koin::from_parts(4_500, 0),
        "Fine-tuning on 8x A100, 48h turnaround".into(),
        Some(rfp.max_budget),
    )?;
    println!(
        "Proposal {} submitted (price: {})",
        proposal.id, proposal.price
    );

    rfp.close()?;
    println!("RFP closed for submissions");

    // ── Phase 5: Escrow Settlement ─────────────────────────────────
    println!("\n── Phase 5: Escrow Settlement ──\n");

    let pre_total = koinon_settlement::invariant::total_balances(&state.ledger);
    println!("Pre-escrow total balances: {}", pre_total);

    let mut escrow = Escrow::new(
        agent_compute,
        agent_data,
        platform,
        Koin::from_parts(880, 0),
        Koin::from_parts(44, 0), // 5% platform fee
    )?;
    println!(
        "Created escrow {} (price: {}, fee: {}, seller proceeds: {})",
        escrow.id,
        escrow.price,
        escrow.platform_fee,
        escrow.seller_proceeds()
    );

    // Lock escrow — atomically deducts from buyer into escrow pool
    escrow.lock(&mut state.ledger, &mut state.account_nonces)?;
    println!("Locked 880.000000 K from agent_compute into escrow");

    // Release escrow: seller gets price - fee, platform keeps fee
    let seller_proceeds = escrow.seller_proceeds();
    let fee = escrow.platform_fee;
    escrow.release(&mut state.ledger, &mut state.account_nonces)?;
    state.escrows.insert(escrow.id, escrow.clone());
    println!(
        "Released escrow → agent_data received {}, platform retained {}",
        seller_proceeds, fee
    );

    // ── Phase 6: Reputation ────────────────────────────────────────
    println!("\n── Phase 6: Reputation Scoring ──\n");

    state.reputation.record_success(agent_data, 5);
    state.reputation.record_success(agent_data, 4);
    let trust = state.reputation.trust_score(&agent_data);
    state.knowledge.assert_trust_score(agent_data, trust);
    println!(
        "agent_data: trust={:.1}, completed={}, disputes={}",
        trust,
        state.reputation.completed_count(&agent_data),
        state.reputation.dispute_count(&agent_data),
    );

    state.reputation.record_success(agent_compute, 5);
    let trust_compute = state.reputation.trust_score(&agent_compute);
    state
        .knowledge
        .assert_trust_score(agent_compute, trust_compute);
    println!(
        "agent_compute: trust={:.1}, completed={}, disputes={}",
        trust_compute,
        state.reputation.completed_count(&agent_compute),
        state.reputation.dispute_count(&agent_compute),
    );

    // Re-query providers — now with reputation data
    state.knowledge.run_inference();
    let ranked = state.knowledge.ranked_providers_for("llm_inference");
    println!("\nRanked providers for 'llm_inference':");
    for (i, (id, score)) in ranked.iter().enumerate() {
        println!("  {}. {} (trust: {:.2})", i + 1, id, score);
    }

    // ── Phase 7: Conservation Invariant ────────────────────────────
    println!("\n── Phase 7: Conservation Invariant Verification ──\n");

    let post_total = koinon_settlement::invariant::total_balances(&state.ledger);
    println!("Post-settlement total balances: {}", post_total);
    println!("Pre-settlement total balances:  {}", pre_total);

    assert_eq!(
        pre_total, post_total,
        "CONSERVATION VIOLATED! pre={}, post={}",
        pre_total, post_total
    );
    println!("\nConservation invariant HOLDS!");

    println!("\n── Final Balances ──\n");
    println!("  principal:    {}", state.ledger.balance_of(principal));
    println!(
        "  agent_compute: {}",
        state.ledger.balance_of(agent_compute)
    );
    println!("  agent_data:   {}", state.ledger.balance_of(agent_data));
    println!("  platform:     {}", state.ledger.balance_of(platform));

    println!("\n── Summary ──\n");
    println!("  Transactions: {}", state.ledger.len());
    println!("  Accounts:     {}", state.accounts.len());
    println!("  Mandates:     {}", state.mandate_store.len());
    println!("  Knowledge:    {} facts", state.knowledge.fact_count());

    println!("\n╔══════════════════════════════════════════════════════════════╗");
    println!("║  Demo Complete — Full M2M Economy Flow Verified             ║");
    println!("╚══════════════════════════════════════════════════════════════╝");

    Ok(())
}
