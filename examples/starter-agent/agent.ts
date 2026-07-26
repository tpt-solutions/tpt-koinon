#!/usr/bin/env tsx
/**
 * Koinon Starter Agent
 *
 * A minimal agent that connects to the Koinon network, checks its mandate,
 * discovers RFPs, submits proposals, and settles payments via escrow.
 *
 * Run: npx tsx agent.ts
 */

import { KoinonClient } from "../../sdk/src/index.js";

// ── Configuration ──────────────────────────────────────────────────
const API_BASE = process.env.KOINON_API_URL ?? "http://localhost:8080";
const API_KEY = process.env.KOINON_API_KEY ?? "dev-key-12345";

// The agent's identity and its human principal
let agentAccountId: string;
let principalAccountId: string;

const client = new KoinonClient(API_BASE, API_KEY);

// ── Helpers ────────────────────────────────────────────────────────

function log(step: string, msg: string) {
  console.log(`[${step}] ${msg}`);
}

function nanoToUsd(nano: number): string {
  return `$${(nano / 1e6).toFixed(2)}`;
}

// ── Step 1: Connect and create identities ──────────────────────────

async function setup() {
  log("setup", "Connecting to Koinon control plane...");

  const health = await fetch(`${API_BASE}/health`);
  if (!health.ok) throw new Error("API is not reachable");
  log("setup", "Connected");

  // Create accounts for the principal (human) and agent (AI)
  const principal = await client.createAccount();
  principalAccountId = principal.id;
  log("setup", `Principal account: ${principalAccountId}`);

  const agent = await client.createAccount();
  agentAccountId = agent.id;
  log("setup", `Agent account: ${agentAccountId}`);

  // Fund the principal so it can fund the agent
  await client.fundAccount(principalAccountId, 10_000_000);
  log("setup", `Funded principal: ${nanoToUsd(10_000_000)}`);
}

// ── Step 2: Check mandate status ───────────────────────────────────

async function checkMandate() {
  log("mandate", "Issuing spending mandate from principal to agent...");

  const mandate = await client.issueMandate(
    principalAccountId,
    agentAccountId,
    2_000_000 // max $2.00
  );

  log("mandate", `Mandate: ${mandate.id}`);
  log("mandate", `Status: ${mandate.status}`);
  log("mandate", `Max spend: ${nanoToUsd(mandate.max_spend)}`);

  if (mandate.status !== "active") {
    throw new Error(`Mandate is not active: ${mandate.status}`);
  }

  return mandate;
}

// ── Step 3: List available RFPs ────────────────────────────────────

async function listRFPs() {
  log("discover", "Querying open RFPs...");

  const rfps = await client.listRFPs();
  const openRfps = rfps.filter((r: any) => r.status === "Open");

  log("discover", `Found ${openRfps.length} open RFPs`);

  for (const rfp of openRfps) {
    log("discover", `  RFP ${rfp.id}: ${rfp.description} (budget: ${nanoToUsd(rfp.max_budget)})`);
  }

  return openRfps;
}

// ── Step 4: Submit a proposal ──────────────────────────────────────

async function submitProposal(rfpId: string) {
  log("proposal", `Submitting proposal for RFP ${rfpId}...`);

  const proposal = await client.submitProposal(
    rfpId,
    agentAccountId,
    500_000, // our price: $0.50
    "High-quality inference service with 99.9% uptime"
  );

  log("proposal", `Proposal submitted: ${proposal.id}`);
  log("proposal", `Price: ${nanoToUsd(proposal.price)}`);
  log("proposal", `Status: ${proposal.status}`);

  return proposal;
}

// ── Step 5: Monitor for accepted proposals ─────────────────────────

async function monitorProposal(proposalId: string) {
  log("monitor", "Waiting for proposal to be accepted...");

  // Poll for acceptance (in production, use webhooks or SSE)
  for (let attempt = 0; attempt < 10; attempt++) {
    const proposals = await client.listProposals();
    const current = proposals.find((p: any) => p.id === proposalId);

    if (current?.status === "Accepted") {
      log("monitor", "Proposal accepted!");
      return current;
    }

    log("monitor", `  Attempt ${attempt + 1}: status=${current?.status ?? "unknown"}`);
    await new Promise((r) => setTimeout(r, 1000));
  }

  log("monitor", "Proposal not yet accepted (continuing with demo)");
  return null;
}

// ── Step 6: Execute payment via escrow ─────────────────────────────

async function executePayment() {
  log("payment", "Creating escrow for payment...");

  // Ensure agent has funds
  await client.fundAccount(agentAccountId, 1_000_000);

  // Find a provider to pay (use any existing account)
  const accounts = await client.listAccounts();
  const providerAccount = accounts.find((a: any) => a.id !== agentAccountId);

  if (!providerAccount) {
    log("payment", "No provider found, creating one...");
    const newProvider = await client.createAccount();
    await client.fundAccount(newProvider.id, 500_000);
    return executePaymentWith(newProvider.id);
  }

  return executePaymentWith(providerAccount.id);
}

async function executePaymentWith(providerId: string) {
  const escrow = await client.createEscrow(
    agentAccountId,
    providerId,
    500_000, // price: $0.50
    25_000   // fee: $0.025
  );

  log("payment", `Escrow created: ${escrow.id}`);
  log("payment", `State: ${escrow.state}`);

  // Release payment
  const released = await client.releaseEscrow(escrow.id);
  log("payment", `Escrow released, state: ${released.state}`);

  return released;
}

// ── Step 7: Report status ──────────────────────────────────────────

async function reportStatus() {
  log("status", "Final status report");

  const balance = await client.getBalance(agentAccountId);
  log("status", `Agent balance: ${balance.balance} nano-Koin (${nanoToUsd(balance.balance)})`);

  const stats = await client.getStats();
  log("status", `Total transactions: ${stats.transactions}`);
  log("status", `Total accounts: ${stats.accounts}`);
  log("status", `Total mandates: ${stats.mandates}`);
  log("status", `Total escrows: ${stats.escrows}`);
  log("status", `Knowledge facts: ${stats.knowledge_facts}`);

  log("status", "Agent workflow complete");
}

// ── Main loop ──────────────────────────────────────────────────────

async function main() {
  try {
    await setup();
    await checkMandate();
    const openRfps = await listRFPs();

    if (openRfps.length > 0) {
      const proposal = await submitProposal(openRfps[0].id);
      await monitorProposal(proposal.id);
    }

    await executePayment();
    await reportStatus();
  } catch (err) {
    console.error("Agent error:", err);
    process.exit(1);
  }
}

main();
