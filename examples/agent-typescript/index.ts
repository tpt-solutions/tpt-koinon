#!/usr/bin/env tsx
/**
 * TPT-Koinon TypeScript Example Agent
 *
 * Demonstrates the full agent workflow:
 *   1. Connect to the Koinon SDK
 *   2. Create and fund accounts
 *   3. Issue a mandate from a human principal
 *   4. Register capabilities in the knowledge base
 *   5. Discover service providers via fact queries
 *   6. Create an RFP and submit a proposal
 *   7. Negotiate a price
 *   8. Execute payment via escrow
 *   9. Verify conservation of value
 *
 * Run: npx tsx index.ts
 */

import { KoinonClient } from "../../sdk/src/index.js";

const API_BASE = process.env.KOINON_API_URL ?? "http://localhost:8080";
const API_KEY = process.env.KOINON_API_KEY ?? "dev-key-12345";

async function main() {
  // ── Step 1: Connect to the Koinon control plane ─────────────────
  console.log("=== Step 1: Connecting to Koinon ===");
  const client = new KoinonClient(API_BASE, API_KEY);

  const health = await fetch(`${API_BASE}/health`);
  const { status } = await health.json() as { status: string };
  console.log(`  Health: ${status}`);

  // ── Step 2: Create accounts ──────────────────────────────────────
  console.log("\n=== Step 2: Creating accounts ===");

  const principal = await client.createAccount();
  console.log(`  Principal (human): ${principal.id}`);

  const agent = await client.createAccount();
  console.log(`  Agent (AI):        ${agent.id}`);

  const provider = await client.createAccount();
  console.log(`  Provider:          ${provider.id}`);

  // ── Step 3: Fund accounts ────────────────────────────────────────
  console.log("\n=== Step 3: Funding accounts ===");

  await client.fundAccount(principal.id, 5_000_000); // $5.00
  console.log(`  Funded principal:  5,000,000 nano-Koin ($5.00)`);

  await client.fundAccount(provider.id, 2_000_000); // $2.00
  console.log(`  Funded provider:   2,000,000 nano-Koin ($2.00)`);

  // ── Step 4: Issue a mandate (human delegates to agent) ───────────
  console.log("\n=== Step 4: Issuing mandate ===");

  const mandate = await client.issueMandate(principal.id, agent.id, 1_000_000);
  console.log(`  Mandate: ${mandate.id}`);
  console.log(`  Principal ${mandate.principal_id} -> Agent ${mandate.agent_id}`);
  console.log(`  Max spend: ${mandate.max_spend} nano-Koin ($${(mandate.max_spend / 1e6).toFixed(2)})`);
  console.log(`  Status: ${mandate.status}`);

  // ── Step 5: Register capabilities in the knowledge base ──────────
  console.log("\n=== Step 5: Registering capabilities ===");

  await client.assertFact(provider.id, "capability", "llm_inference", 0.95);
  await client.assertFact(provider.id, "capability", "gpu_compute", 0.98);
  await client.assertFact(provider.id, "pricing_per_hour", "gpu_a100", 0.90);
  console.log("  Provider capabilities registered");

  // ── Step 6: Discover providers via knowledge base queries ─────────
  console.log("\n=== Step 6: Discovering providers ===");

  const gpuProviders = await client.queryFacts(undefined, "capability");
  console.log(`  Found ${gpuProviders.length} capability facts:`);
  for (const fact of gpuProviders) {
    console.log(`    ${fact.subject} ${fact.predicate} ${fact.object} (confidence: ${fact.confidence})`);
  }

  // ── Step 7: Negotiate a price ────────────────────────────────────
  console.log("\n=== Step 7: Negotiating price ===");

  const negotiation = await client.createNegotiation(
    agent.id,
    provider.id,
    "LLM inference API"
  );
  console.log(`  Negotiation started: ${negotiation.id}`);

  // Conclude with agreed price (in real scenario, this would be multi-round)
  const concluded = await client.concludeNegotiation(
    negotiation.id,
    "Agreed",
    500_000 // $0.50 agreed price
  );
  console.log(`  Outcome: ${concluded.outcome}, Price: ${concluded.agreed_price} nano-Koin`);

  // ── Step 8: Create escrow for the payment ────────────────────────
  console.log("\n=== Step 8: Creating escrow ===");

  const escrow = await client.createEscrow(
    agent.id,
    provider.id,
    500_000, // price
    25_000   // 5% platform fee
  );
  console.log(`  Escrow created: ${escrow.id}`);
  console.log(`  Price: ${escrow.price} nano-Koin ($${(escrow.price / 1e6).toFixed(2)})`);
  console.log(`  Fee:   ${escrow.platform_fee} nano-Koin`);
  console.log(`  State: ${escrow.state}`);

  // ── Step 9: Release escrow (conservation verified server-side) ───
  console.log("\n=== Step 9: Releasing escrow ===");

  const released = await client.releaseEscrow(escrow.id);
  console.log(`  Escrow state: ${released.state}`);

  // Verify balances
  const agentBalance = await client.getBalance(agent.id);
  const providerBalance = await client.getBalance(provider.id);
  console.log(`  Agent balance:   ${agentBalance.balance} nano-Koin`);
  console.log(`  Provider balance: ${providerBalance.balance} nano-Koin`);

  // ── Step 10: Check system stats ──────────────────────────────────
  console.log("\n=== Step 10: System stats ===");

  const stats = await client.getStats();
  console.log(`  Transactions: ${stats.transactions}`);
  console.log(`  Accounts:     ${stats.accounts}`);
  console.log(`  Mandates:     ${stats.mandates}`);
  console.log(`  Escrows:      ${stats.escrows}`);
  console.log(`  RFPs:         ${stats.rfps}`);
  console.log(`  Proposals:    ${stats.proposals}`);
  console.log(`  Negotiations: ${stats.negotiations}`);
  console.log(`  Knowledge:    ${stats.knowledge_facts}`);

  console.log("\n=== Agent workflow complete ===");
}

main().catch((err) => {
  console.error("Agent failed:", err);
  process.exit(1);
});
