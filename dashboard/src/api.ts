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
  started_at: string;
  last_checkpoint: string;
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

class ApiClient {
  private base = "";

  private async get<T>(path: string, params?: Record<string, string>): Promise<T> {
    const url = params ? `${path}?${new URLSearchParams(params)}` : path;
    const res = await fetch(url);
    if (!res.ok) throw new Error(`${res.statusText}`);
    return res.json() as Promise<T>;
  }

  private async post<T>(path: string, body?: unknown): Promise<T> {
    const res = await fetch(path, {
      method: "POST",
      headers: body ? { "Content-Type": "application/json" } : undefined,
      body: body ? JSON.stringify(body) : undefined,
    });
    if (!res.ok) throw new Error(`${res.statusText}`);
    return res.json() as Promise<T>;
  }

  // Accounts
  listAccounts = () => this.get<Account[]>("/accounts");
  createAccount = () => this.post<Account>("/accounts");
  fundAccount = (id: string, amount: number) =>
    this.post<Account>("/accounts/fund", { account_id: id, amount });
  getBalance = (id: string) => this.get<Account>("/accounts/balance", { account_id: id });

  // Mandates
  listMandates = () => this.get<Mandate[]>("/mandates");
  issueMandate = (principalId: string, agentId: string, maxSpend: number) =>
    this.post<Mandate>("/mandates", { principal_id: principalId, agent_id: agentId, max_spend: maxSpend });

  // Transfers
  transfer = (from: string, to: string, amount: number) =>
    this.post<{ transaction_id: string }>("/transfers", { from_account: from, to_account: to, amount });
  listTransactions = () => this.get<Transaction[]>("/transactions");

  // Escrows
  listEscrows = () => this.get<Escrow[]>("/escrows");
  createEscrow = (buyerId: string, sellerId: string, price: number, fee: number) =>
    this.post<Escrow>("/escrows", { buyer_id: buyerId, seller_id: sellerId, price, platform_fee: fee });
  releaseEscrow = (id: string) => this.post<Escrow>(`/escrows/release?escrow_id=${id}`);
  refundEscrow = (id: string) => this.post<Escrow>(`/escrows/refund?escrow_id=${id}`);

  // Streams
  listStreams = () => this.get<StreamingPayment[]>("/streams");
  createStream = (payerId: string, payeeId: string, rate: number, max: number) =>
    this.post<StreamingPayment>("/streams", { payer_id: payerId, payee_id: payeeId, rate_per_second: rate, max_total: max });
  checkpointStream = (id: string) => this.post<StreamingPayment>(`/streams/checkpoint?stream_id=${id}`);

  // RFPs & Proposals
  listRFPs = () => this.get<RFP[]>("/rfps");
  listProposals = () => this.get<Proposal[]>("/proposals");
  createRFP = (requesterId: string, description: string, category: string, maxBudget: number) =>
    this.post<RFP>("/rfps", { requester_id: requesterId, description, category, max_budget: maxBudget });
  submitProposal = (rfpId: string, providerId: string, price: number, description: string) =>
    this.post<Proposal>("/proposals", { rfp_id: rfpId, provider_id: providerId, price, description });
  closeRFP = (id: string) => this.post<RFP>(`/rfps/close?rfp_id=${id}`);

  // Negotiations
  listNegotiations = () => this.get<Negotiation[]>("/negotiations");
  createNegotiation = (buyerId: string, sellerId: string, service: string) =>
    this.post<Negotiation>("/negotiations", { buyer_id: buyerId, seller_id: sellerId, service });

  // Reputation
  rateProvider = (providerId: string, rating: number) =>
    this.post<Reputation>("/reputation/rate", { provider_id: providerId, rating });
  getReputation = (providerId: string) =>
    this.get<Reputation>("/reputation", { provider_id: providerId });

  // Knowledge Base
  assertFact = (subject: string, predicate: string, object: string, confidence = 1.0) =>
    this.post<AgentFact>("/facts/assert", { subject, predicate, object, confidence });
  queryFacts = (subject?: string, predicate?: string) => {
    const params: Record<string, string> = {};
    if (subject) params.subject = subject;
    if (predicate) params.predicate = predicate;
    return this.get<AgentFact[]>("/facts", params);
  };

  // Fiat Bridge
  fiatOnRamp = (accountId: string, amount: number, reference: string) =>
    this.post<FiatTransaction>("/fiat/on-ramp", { account_id: accountId, amount, reference });
  fiatOffRamp = (accountId: string, amount: number, reference: string) =>
    this.post<FiatTransaction>("/fiat/off-ramp", { account_id: accountId, amount, reference });
  listFiatTransactions = (accountId?: string) => {
    const params: Record<string, string> = {};
    if (accountId) params.account_id = accountId;
    return this.get<FiatTransaction[]>("/fiat/transactions", params);
  };

  // Stats
  getStats = () => this.get<Stats>("/stats");
}

export const api = new ApiClient();
