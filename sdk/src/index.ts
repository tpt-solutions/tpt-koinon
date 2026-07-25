/// One Koin = 10^-6 USD. Stored as a string to avoid floating-point.
export type KoinAmount = string;

export interface Account {
  id: string;
  balance: number;
}

export interface Mandate {
  id: string;
  principal_id: string;
  agent_id: string;
  max_spend: number;
  spent: number;
  status: "active" | "suspended" | "revoked" | "expired";
}

export interface Transaction {
  id: string;
  kind: string;
  from_account: string;
  to_account: string;
  amount: number;
  nonce: number;
}

export interface Escrow {
  id: string;
  buyer_id: string;
  seller_id: string;
  platform_id: string;
  price: number;
  platform_fee: number;
  state: "Pending" | "Released" | "Refunded";
}

export interface StreamingPayment {
  id: string;
  payer_id: string;
  payee_id: string;
  rate_per_second: number;
  max_total: number;
  total_streamed: number;
  state: "Active" | "Paused" | "Terminated";
}

export interface RFP {
  id: string;
  requester_id: string;
  description: string;
  category: string;
  max_budget: number;
  status: "Open" | "Closed" | "Awarded" | "Expired";
  deadline: string;
}

export interface Proposal {
  id: string;
  rfp_id: string;
  provider_id: string;
  price: number;
  description: string;
  status: "Submitted" | "Accepted" | "Rejected" | "Withdrawn";
}

export interface Negotiation {
  id: string;
  buyer_id: string;
  seller_id: string;
  service: string;
  outcome?: "Agreed" | "TimedOut" | "Aborted";
  agreed_price?: number;
}

export interface AgentFact {
  subject: string;
  predicate: string;
  object: string;
  confidence: number;
}

export interface Reputation {
  provider: string;
  average: number;
  count: number;
}

export interface Stats {
  transactions: number;
  accounts: number;
  mandates: number;
  escrows: number;
  streams: number;
  rfps: number;
  proposals: number;
  negotiations: number;
  knowledge_facts: number;
}

export interface FiatTransaction {
  id: string;
  account_id: string;
  type: "on-ramp" | "off-ramp";
  amount: number;
  status: string;
  created_at: string;
  reference: string;
}

export class KoinonClient {
  private baseUrl: string;

  constructor(baseUrl: string = "http://localhost:8080") {
    this.baseUrl = baseUrl;
  }

  // ── Account Operations ─────────────────────────────────────────

  async listAccounts(): Promise<Account[]> {
    const res = await fetch(`${this.baseUrl}/accounts`);
    if (!res.ok) throw new Error(`listAccounts failed: ${res.statusText}`);
    return res.json() as Promise<Account[]>;
  }

  async createAccount(): Promise<Account> {
    const res = await fetch(`${this.baseUrl}/accounts`, { method: "POST" });
    if (!res.ok) throw new Error(`createAccount failed: ${res.statusText}`);
    return res.json() as Promise<Account>;
  }

  async fundAccount(accountId: string, amount: number): Promise<Account> {
    const res = await fetch(`${this.baseUrl}/accounts/fund`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: accountId, amount }),
    });
    if (!res.ok) throw new Error(`fundAccount failed: ${res.statusText}`);
    return res.json() as Promise<Account>;
  }

  async getBalance(accountId: string): Promise<Account> {
    const res = await fetch(`${this.baseUrl}/accounts/balance?account_id=${accountId}`);
    if (!res.ok) throw new Error(`getBalance failed: ${res.statusText}`);
    return res.json() as Promise<Account>;
  }

  // ── Mandate Operations ─────────────────────────────────────────

  async listMandates(): Promise<Mandate[]> {
    const res = await fetch(`${this.baseUrl}/mandates`);
    if (!res.ok) throw new Error(`listMandates failed: ${res.statusText}`);
    return res.json() as Promise<Mandate[]>;
  }

  async issueMandate(principalId: string, agentId: string, maxSpend: number): Promise<Mandate> {
    const res = await fetch(`${this.baseUrl}/mandates`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ principal_id: principalId, agent_id: agentId, max_spend: maxSpend }),
    });
    if (!res.ok) throw new Error(`issueMandate failed: ${res.statusText}`);
    return res.json() as Promise<Mandate>;
  }

  // ── Transfer Operations ────────────────────────────────────────

  async transfer(from: string, to: string, amount: number): Promise<{ transaction_id: string }> {
    const res = await fetch(`${this.baseUrl}/transfers`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ from_account: from, to_account: to, amount }),
    });
    if (!res.ok) throw new Error(`transfer failed: ${res.statusText}`);
    return res.json() as Promise<{ transaction_id: string }>;
  }

  async listTransactions(): Promise<Transaction[]> {
    const res = await fetch(`${this.baseUrl}/transactions`);
    if (!res.ok) throw new Error(`listTransactions failed: ${res.statusText}`);
    return res.json() as Promise<Transaction[]>;
  }

  // ── Escrow Operations ──────────────────────────────────────────

  async listEscrows(): Promise<Escrow[]> {
    const res = await fetch(`${this.baseUrl}/escrows`);
    if (!res.ok) throw new Error(`listEscrows failed: ${res.statusText}`);
    return res.json() as Promise<Escrow[]>;
  }

  async createEscrow(buyerId: string, sellerId: string, price: number, fee: number): Promise<Escrow> {
    const res = await fetch(`${this.baseUrl}/escrows`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ buyer_id: buyerId, seller_id: sellerId, price, platform_fee: fee }),
    });
    if (!res.ok) throw new Error(`createEscrow failed: ${res.statusText}`);
    return res.json() as Promise<Escrow>;
  }

  async releaseEscrow(escrowId: string): Promise<Escrow> {
    const res = await fetch(`${this.baseUrl}/escrows/release?escrow_id=${escrowId}`, {
      method: "POST",
    });
    if (!res.ok) throw new Error(`releaseEscrow failed: ${res.statusText}`);
    return res.json() as Promise<Escrow>;
  }

  async refundEscrow(escrowId: string): Promise<Escrow> {
    const res = await fetch(`${this.baseUrl}/escrows/refund?escrow_id=${escrowId}`, {
      method: "POST",
    });
    if (!res.ok) throw new Error(`refundEscrow failed: ${res.statusText}`);
    return res.json() as Promise<Escrow>;
  }

  // ── Streaming Payment Operations ───────────────────────────────

  async listStreams(): Promise<StreamingPayment[]> {
    const res = await fetch(`${this.baseUrl}/streams`);
    if (!res.ok) throw new Error(`listStreams failed: ${res.statusText}`);
    return res.json() as Promise<StreamingPayment[]>;
  }

  async createStream(payerId: string, payeeId: string, ratePerSecond: number, maxTotal: number): Promise<StreamingPayment> {
    const res = await fetch(`${this.baseUrl}/streams`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ payer_id: payerId, payee_id: payeeId, rate_per_second: ratePerSecond, max_total: maxTotal }),
    });
    if (!res.ok) throw new Error(`createStream failed: ${res.statusText}`);
    return res.json() as Promise<StreamingPayment>;
  }

  async checkpointStream(streamId: string): Promise<StreamingPayment> {
    const res = await fetch(`${this.baseUrl}/streams/checkpoint?stream_id=${streamId}`, {
      method: "POST",
    });
    if (!res.ok) throw new Error(`checkpointStream failed: ${res.statusText}`);
    return res.json() as Promise<StreamingPayment>;
  }

  // ── RFP & Proposal Operations ──────────────────────────────────

  async listRFPs(): Promise<RFP[]> {
    const res = await fetch(`${this.baseUrl}/rfps`);
    if (!res.ok) throw new Error(`listRFPs failed: ${res.statusText}`);
    return res.json() as Promise<RFP[]>;
  }

  async listProposals(): Promise<Proposal[]> {
    const res = await fetch(`${this.baseUrl}/proposals`);
    if (!res.ok) throw new Error(`listProposals failed: ${res.statusText}`);
    return res.json() as Promise<Proposal[]>;
  }

  async createRFP(requesterId: string, description: string, category: string, maxBudget: number): Promise<RFP> {
    const res = await fetch(`${this.baseUrl}/rfps`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ requester_id: requesterId, description, category, max_budget: maxBudget }),
    });
    if (!res.ok) throw new Error(`createRFP failed: ${res.statusText}`);
    return res.json() as Promise<RFP>;
  }

  async submitProposal(rfpId: string, providerId: string, price: number, description: string): Promise<Proposal> {
    const res = await fetch(`${this.baseUrl}/proposals`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ rfp_id: rfpId, provider_id: providerId, price, description }),
    });
    if (!res.ok) throw new Error(`submitProposal failed: ${res.statusText}`);
    return res.json() as Promise<Proposal>;
  }

  async closeRFP(rfpId: string): Promise<RFP> {
    const res = await fetch(`${this.baseUrl}/rfps/close?rfp_id=${rfpId}`, { method: "POST" });
    if (!res.ok) throw new Error(`closeRFP failed: ${res.statusText}`);
    return res.json() as Promise<RFP>;
  }

  // ── Negotiation Operations ─────────────────────────────────────

  async listNegotiations(): Promise<Negotiation[]> {
    const res = await fetch(`${this.baseUrl}/negotiations`);
    if (!res.ok) throw new Error(`listNegotiations failed: ${res.statusText}`);
    return res.json() as Promise<Negotiation[]>;
  }

  async createNegotiation(buyerId: string, sellerId: string, service: string): Promise<Negotiation> {
    const res = await fetch(`${this.baseUrl}/negotiations`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ buyer_id: buyerId, seller_id: sellerId, service }),
    });
    if (!res.ok) throw new Error(`createNegotiation failed: ${res.statusText}`);
    return res.json() as Promise<Negotiation>;
  }

  // ── Reputation Operations ──────────────────────────────────────

  async rateProvider(providerId: string, rating: number): Promise<Reputation> {
    const res = await fetch(`${this.baseUrl}/reputation/rate`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ provider_id: providerId, rating }),
    });
    if (!res.ok) throw new Error(`rateProvider failed: ${res.statusText}`);
    return res.json() as Promise<Reputation>;
  }

  async getReputation(providerId: string): Promise<Reputation> {
    const res = await fetch(`${this.baseUrl}/reputation?provider_id=${providerId}`);
    if (!res.ok) throw new Error(`getReputation failed: ${res.statusText}`);
    return res.json() as Promise<Reputation>;
  }

  // ── Knowledge Base Operations (tpt-eve) ────────────────────────

  async assertFact(subject: string, predicate: string, object: string, confidence: number = 1.0): Promise<AgentFact> {
    const res = await fetch(`${this.baseUrl}/facts/assert`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ subject, predicate, object, confidence }),
    });
    if (!res.ok) throw new Error(`assertFact failed: ${res.statusText}`);
    return res.json() as Promise<AgentFact>;
  }

  async queryFacts(subject?: string, predicate?: string): Promise<AgentFact[]> {
    const params = new URLSearchParams();
    if (subject) params.set("subject", subject);
    if (predicate) params.set("predicate", predicate);
    const res = await fetch(`${this.baseUrl}/facts?${params.toString()}`);
    if (!res.ok) throw new Error(`queryFacts failed: ${res.statusText}`);
    return res.json() as Promise<AgentFact[]>;
  }

  // ── Fiat Bridge Operations ─────────────────────────────────────

  async fiatOnRamp(accountId: string, amount: number, reference: string): Promise<FiatTransaction> {
    const res = await fetch(`${this.baseUrl}/fiat/on-ramp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: accountId, amount, reference }),
    });
    if (!res.ok) throw new Error(`fiatOnRamp failed: ${res.statusText}`);
    return res.json() as Promise<FiatTransaction>;
  }

  async fiatOffRamp(accountId: string, amount: number, reference: string): Promise<FiatTransaction> {
    const res = await fetch(`${this.baseUrl}/fiat/off-ramp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: accountId, amount, reference }),
    });
    if (!res.ok) throw new Error(`fiatOffRamp failed: ${res.statusText}`);
    return res.json() as Promise<FiatTransaction>;
  }

  async listFiatTransactions(accountId?: string): Promise<FiatTransaction[]> {
    const params = new URLSearchParams();
    if (accountId) params.set("account_id", accountId);
    const res = await fetch(`${this.baseUrl}/fiat/transactions?${params.toString()}`);
    if (!res.ok) throw new Error(`listFiatTransactions failed: ${res.statusText}`);
    return res.json() as Promise<FiatTransaction[]>;
  }

  // ── System Operations ──────────────────────────────────────────

  async getStats(): Promise<Stats> {
    const res = await fetch(`${this.baseUrl}/stats`);
    if (!res.ok) throw new Error(`getStats failed: ${res.statusText}`);
    return res.json() as Promise<Stats>;
  }
}

export default KoinonClient;
