/// One Koin = 10^-6 USD. Stored as a string to avoid floating-point.
export type KoinAmount = string;

export interface PaginatedResponse<T> {
  data: T[];
  total: number;
  limit: number;
  offset: number;
}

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

export interface AccountSpend {
  account_id: string;
  total_sent: number;
  total_received: number;
  tx_count: number;
  avg_per_tx: number;
  burn_rate_per_sec: number;
  anomaly_score: number;
}

export interface SpendAnalyticsResponse {
  accounts: AccountSpend[];
  summary: {
    total_analyzed: number;
    total_sent_analyzed: number;
    total_transactions: number;
    mean_burn_rate: number;
    anomaly_threshold: number;
    high_anomaly_count: number;
  };
}

export interface Webhook {
  id: string;
  url: string;
  events: string[];
  secret: string;
  active: boolean;
  created_at: string;
}

export interface WebhookEvent {
  id: string;
  webhook_id: string;
  event_type: string;
  payload: unknown;
  status: "pending" | "delivered" | "failed";
  created_at: string;
}

export class KoinonClient {
  private baseUrl: string;
  private apiKey: string | undefined;

  constructor(baseUrl: string = "http://localhost:8080", apiKey?: string) {
    this.baseUrl = baseUrl;
    this.apiKey = apiKey;
  }

  private headers(extra?: Record<string, string>): Record<string, string> {
    const h: Record<string, string> = { ...extra };
    if (this.apiKey) {
      h["X-API-Key"] = this.apiKey;
    }
    return h;
  }

  private async get<T>(url: string): Promise<T> {
    const res = await fetch(url, { headers: this.headers() });
    if (!res.ok) throw new Error(`request failed: ${res.statusText}`);
    return res.json() as Promise<T>;
  }

  private async post<T>(url: string, body?: unknown): Promise<T> {
    const init: RequestInit = {
      method: "POST",
      headers: this.headers({ "Content-Type": "application/json" }),
    };
    if (body !== undefined) init.body = JSON.stringify(body);
    const res = await fetch(url, init);
    if (!res.ok) throw new Error(`request failed: ${res.statusText}`);
    return res.json() as Promise<T>;
  }

  private async getList<T>(url: string): Promise<T[]> {
    const res = await this.get<PaginatedResponse<T> | T[]>(url);
    if (Array.isArray(res)) return res;
    return res.data ?? [];
  }

  // ── Account Operations ─────────────────────────────────────────

  async listAccounts(): Promise<Account[]> {
    return this.getList<Account>(`${this.baseUrl}/accounts`);
  }

  async createAccount(): Promise<Account> {
    return this.post<Account>(`${this.baseUrl}/accounts`);
  }

  async fundAccount(accountId: string, amount: number): Promise<Account> {
    return this.post<Account>(`${this.baseUrl}/accounts/fund`, { account_id: accountId, amount });
  }

  async getBalance(accountId: string): Promise<Account> {
    return this.get<Account>(`${this.baseUrl}/accounts/balance?account_id=${accountId}`);
  }

  // ── Mandate Operations ─────────────────────────────────────────

  async listMandates(): Promise<Mandate[]> {
    return this.getList<Mandate>(`${this.baseUrl}/mandates`);
  }

  async issueMandate(principalId: string, agentId: string, maxSpend: number): Promise<Mandate> {
    return this.post<Mandate>(`${this.baseUrl}/mandates`, { principal_id: principalId, agent_id: agentId, max_spend: maxSpend });
  }

  async revokeMandate(mandateId: string): Promise<Mandate> {
    return this.post<Mandate>(`${this.baseUrl}/mandates/revoke?mandate_id=${mandateId}`);
  }

  // ── Transfer Operations ────────────────────────────────────────

  async transfer(from: string, to: string, amount: number): Promise<{ transaction_id: string }> {
    return this.post<{ transaction_id: string }>(`${this.baseUrl}/transfers`, { from_account: from, to_account: to, amount });
  }

  async listTransactions(): Promise<Transaction[]> {
    return this.getList<Transaction>(`${this.baseUrl}/transactions`);
  }

  // ── Escrow Operations ──────────────────────────────────────────

  async listEscrows(): Promise<Escrow[]> {
    return this.getList<Escrow>(`${this.baseUrl}/escrows`);
  }

  async createEscrow(buyerId: string, sellerId: string, price: number, fee: number): Promise<Escrow> {
    return this.post<Escrow>(`${this.baseUrl}/escrows`, { buyer_id: buyerId, seller_id: sellerId, price, platform_fee: fee });
  }

  async releaseEscrow(escrowId: string): Promise<Escrow> {
    return this.post<Escrow>(`${this.baseUrl}/escrows/release?escrow_id=${escrowId}`);
  }

  async refundEscrow(escrowId: string): Promise<Escrow> {
    return this.post<Escrow>(`${this.baseUrl}/escrows/refund?escrow_id=${escrowId}`);
  }

  // ── Streaming Payment Operations ───────────────────────────────

  async listStreams(): Promise<StreamingPayment[]> {
    return this.getList<StreamingPayment>(`${this.baseUrl}/streams`);
  }

  async createStream(payerId: string, payeeId: string, ratePerSecond: number, maxTotal: number): Promise<StreamingPayment> {
    return this.post<StreamingPayment>(`${this.baseUrl}/streams`, { payer_id: payerId, payee_id: payeeId, rate_per_second: ratePerSecond, max_total: maxTotal });
  }

  async checkpointStream(streamId: string): Promise<StreamingPayment> {
    return this.post<StreamingPayment>(`${this.baseUrl}/streams/checkpoint?stream_id=${streamId}`);
  }

  // ── RFP & Proposal Operations ──────────────────────────────────

  async listRFPs(): Promise<RFP[]> {
    return this.getList<RFP>(`${this.baseUrl}/rfps`);
  }

  async listProposals(): Promise<Proposal[]> {
    return this.getList<Proposal>(`${this.baseUrl}/proposals`);
  }

  async createRFP(requesterId: string, description: string, category: string, maxBudget: number): Promise<RFP> {
    return this.post<RFP>(`${this.baseUrl}/rfps`, { requester_id: requesterId, description, category, max_budget: maxBudget });
  }

  async submitProposal(rfpId: string, providerId: string, price: number, description: string): Promise<Proposal> {
    return this.post<Proposal>(`${this.baseUrl}/proposals`, { rfp_id: rfpId, provider_id: providerId, price, description });
  }

  async closeRFP(rfpId: string): Promise<RFP> {
    return this.post<RFP>(`${this.baseUrl}/rfps/close?rfp_id=${rfpId}`);
  }

  // ── Negotiation Operations ─────────────────────────────────────

  async listNegotiations(): Promise<Negotiation[]> {
    return this.getList<Negotiation>(`${this.baseUrl}/negotiations`);
  }

  async createNegotiation(buyerId: string, sellerId: string, service: string): Promise<Negotiation> {
    return this.post<Negotiation>(`${this.baseUrl}/negotiations`, { buyer_id: buyerId, seller_id: sellerId, service });
  }

  async concludeNegotiation(negotiationId: string, outcome: string, agreedPrice?: number): Promise<Negotiation> {
    return this.post<Negotiation>(`${this.baseUrl}/negotiations/conclude?negotiation_id=${negotiationId}`, { outcome, agreed_price: agreedPrice });
  }

  // ── Reputation Operations ──────────────────────────────────────

  async listReputations(): Promise<Reputation[]> {
    return this.get<Reputation[]>(`${this.baseUrl}/reputation`);
  }

  async rateProvider(providerId: string, rating: number): Promise<Reputation> {
    return this.post<Reputation>(`${this.baseUrl}/reputation/rate`, { provider_id: providerId, rating });
  }

  async getReputation(providerId: string): Promise<Reputation> {
    return this.get<Reputation>(`${this.baseUrl}/reputation?provider_id=${providerId}`);
  }

  // ── Knowledge Base Operations (tpt-eve) ────────────────────────

  async assertFact(subject: string, predicate: string, object: string, confidence: number = 1.0): Promise<AgentFact> {
    return this.post<AgentFact>(`${this.baseUrl}/facts/assert`, { subject, predicate, object, confidence });
  }

  async queryFacts(subject?: string, predicate?: string): Promise<AgentFact[]> {
    const params = new URLSearchParams();
    if (subject) params.set("subject", subject);
    if (predicate) params.set("predicate", predicate);
    return this.getList<AgentFact>(`${this.baseUrl}/facts?${params.toString()}`);
  }

  // ── Fiat Bridge Operations ─────────────────────────────────────

  async fiatOnRamp(accountId: string, amount: number, reference: string): Promise<FiatTransaction> {
    return this.post<FiatTransaction>(`${this.baseUrl}/fiat/on-ramp`, { account_id: accountId, amount, reference });
  }

  async fiatOffRamp(accountId: string, amount: number, reference: string): Promise<FiatTransaction> {
    return this.post<FiatTransaction>(`${this.baseUrl}/fiat/off-ramp`, { account_id: accountId, amount, reference });
  }

  async listFiatTransactions(accountId?: string): Promise<FiatTransaction[]> {
    const params = new URLSearchParams();
    if (accountId) params.set("account_id", accountId);
    return this.getList<FiatTransaction>(`${this.baseUrl}/fiat/transactions?${params.toString()}`);
  }

  // ── Webhook Operations ─────────────────────────────────────────

  async createWebhook(url: string, events: string[]): Promise<Webhook> {
    return this.post<Webhook>(`${this.baseUrl}/webhooks`, { url, events });
  }

  async listWebhooks(): Promise<Webhook[]> {
    return this.getList<Webhook>(`${this.baseUrl}/webhooks`);
  }

  async deleteWebhook(webhookId: string): Promise<void> {
    await this.post(`${this.baseUrl}/webhooks/delete?webhook_id=${webhookId}`);
  }

  // ── Policy Simulation ──────────────────────────────────────────

  async simulateTransfer(mandateId: string, amount: number): Promise<{ authorized: boolean; reason?: string }> {
    return this.post<{ authorized: boolean; reason?: string }>(`${this.baseUrl}/simulate/transfer`, { mandate_id: mandateId, amount });
  }

  // ── Transparency API ──────────────────────────────────────────

  async getMandateSpendHistory(mandateId: string): Promise<Transaction[]> {
    return this.getList<Transaction>(`${this.baseUrl}/transparency/mandates/${mandateId}/spend`);
  }

  async getAccountTransparency(accountId: string): Promise<Transaction[]> {
    return this.getList<Transaction>(`${this.baseUrl}/transparency/accounts/${accountId}/transactions`);
  }

  // ── Analytics ─────────────────────────────────────────────────

  async getSpendAnalytics(): Promise<SpendAnalyticsResponse> {
    return this.get<SpendAnalyticsResponse>(`${this.baseUrl}/analytics/spend`);
  }

  // ── System Operations ──────────────────────────────────────────

  async getStats(): Promise<Stats> {
    return this.get<Stats>(`${this.baseUrl}/stats`);
  }
}

export default KoinonClient;
