import { describe, it, expect, vi, beforeEach } from "vitest";
import { KoinonClient } from "./index";
import type {
  Account,
  Mandate,
  Escrow,
  StreamingPayment,
  RFP,
  Proposal,
  Negotiation,
  Reputation,
  AgentFact,
  FiatTransaction,
  Stats,
  Transaction,
  Webhook,
  PaginatedResponse,
} from "./index";

const MOCK_BASE = "http://mock-server:9999";

function mockFetch(data: unknown, ok = true, statusText = "OK") {
  const response = {
    ok,
    statusText,
    json: () => Promise.resolve(data),
  };
  vi.fn().mockResolvedValue(response);
  (globalThis as any).fetch = vi.fn().mockResolvedValue(response);
  return (globalThis as any).fetch as ReturnType<typeof vi.fn>;
}

function makeClient() {
  return new KoinonClient(MOCK_BASE);
}

// ── Account Operations ─────────────────────────────────────────

describe("Account Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("listAccounts returns accounts", async () => {
    const resp: PaginatedResponse<Account> = { data: [{ id: "a1", balance: 1000 }], total: 1, limit: 50, offset: 0 };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.listAccounts();
    expect(result).toEqual(resp.data);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/accounts`, { headers: {} });
  });

  it("createAccount sends POST", async () => {
    const account: Account = { id: "a2", balance: 0 };
    const fn = mockFetch(account);
    const client = makeClient();
    const result = await client.createAccount();
    expect(result).toEqual(account);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/accounts`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
    });
  });

  it("fundAccount sends JSON body", async () => {
    const account: Account = { id: "a1", balance: 5000 };
    const fn = mockFetch(account);
    const client = makeClient();
    const result = await client.fundAccount("a1", 5000);
    expect(result).toEqual(account);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/accounts/fund`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: "a1", amount: 5000 }),
    });
  });

  it("getBalance sends query param", async () => {
    const account: Account = { id: "a1", balance: 2500 };
    const fn = mockFetch(account);
    const client = makeClient();
    const result = await client.getBalance("a1");
    expect(result).toEqual(account);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/accounts/balance?account_id=a1`, { headers: {} });
  });
});

// ── Transfer Operations ────────────────────────────────────────

describe("Transfer Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("transfer returns transaction_id", async () => {
    const resp = { transaction_id: "tx1" };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.transfer("a1", "a2", 100);
    expect(result).toEqual(resp);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/transfers`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ from_account: "a1", to_account: "a2", amount: 100 }),
    });
  });

  it("transfer throws on failure", async () => {
    mockFetch(null, false, "Bad Request");
    const client = makeClient();
    await expect(client.transfer("a1", "a2", 100)).rejects.toThrow("request failed: Bad Request");
  });

  it("listTransactions returns array", async () => {
    const resp: PaginatedResponse<Transaction> = {
      data: [{ id: "tx1", kind: "transfer", from_account: "a1", to_account: "a2", amount: 100, nonce: 1 }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listTransactions();
    expect(result).toEqual(resp.data);
  });
});

// ── Mandate Operations ─────────────────────────────────────────

describe("Mandate Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("listMandates returns mandates", async () => {
    const resp: PaginatedResponse<Mandate> = {
      data: [{ id: "m1", principal_id: "p1", agent_id: "a1", max_spend: 5000, spent: 100, status: "active" }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listMandates();
    expect(result).toEqual(resp.data);
  });

  it("issueMandate sends correct body", async () => {
    const mandate: Mandate = {
      id: "m2",
      principal_id: "p1",
      agent_id: "a2",
      max_spend: 10000,
      spent: 0,
      status: "active",
    };
    const fn = mockFetch(mandate);
    const client = makeClient();
    const result = await client.issueMandate("p1", "a2", 10000);
    expect(result).toEqual(mandate);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/mandates`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ principal_id: "p1", agent_id: "a2", max_spend: 10000 }),
    });
  });

  it("issueMandate throws on error", async () => {
    mockFetch(null, false, "Forbidden");
    const client = makeClient();
    await expect(client.issueMandate("p1", "a2", 10000)).rejects.toThrow("request failed: Forbidden");
  });
});

// ── Escrow Operations ──────────────────────────────────────────

describe("Escrow Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("createEscrow returns pending escrow", async () => {
    const escrow: Escrow = {
      id: "e1",
      buyer_id: "b1",
      seller_id: "s1",
      platform_id: "plat1",
      price: 1000,
      platform_fee: 50,
      state: "Pending",
    };
    const fn = mockFetch(escrow);
    const client = makeClient();
    const result = await client.createEscrow("b1", "s1", 1000, 50);
    expect(result).toEqual(escrow);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/escrows`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ buyer_id: "b1", seller_id: "s1", price: 1000, platform_fee: 50 }),
    });
  });

  it("releaseEscrow sends POST with escrow_id param", async () => {
    const escrow: Escrow = {
      id: "e1",
      buyer_id: "b1",
      seller_id: "s1",
      platform_id: "plat1",
      price: 1000,
      platform_fee: 50,
      state: "Released",
    };
    const fn = mockFetch(escrow);
    const client = makeClient();
    const result = await client.releaseEscrow("e1");
    expect(result).toEqual(escrow);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/escrows/release?escrow_id=e1`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
    });
  });

  it("refundEscrow sends POST with escrow_id param", async () => {
    const escrow: Escrow = {
      id: "e1",
      buyer_id: "b1",
      seller_id: "s1",
      platform_id: "plat1",
      price: 1000,
      platform_fee: 50,
      state: "Refunded",
    };
    const fn = mockFetch(escrow);
    const client = makeClient();
    const result = await client.refundEscrow("e1");
    expect(result).toEqual(escrow);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/escrows/refund?escrow_id=e1`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
    });
  });

  it("listEscrows returns array", async () => {
    const resp: PaginatedResponse<Escrow> = {
      data: [{ id: "e1", buyer_id: "b1", seller_id: "s1", platform_id: "plat1", price: 1000, platform_fee: 50, state: "Pending" }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listEscrows();
    expect(result).toEqual(resp.data);
  });
});

// ── Streaming Payment Operations ───────────────────────────────

describe("Streaming Payment Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("createStream returns stream", async () => {
    const stream: StreamingPayment = {
      id: "s1",
      payer_id: "p1",
      payee_id: "pe1",
      rate_per_second: 10,
      max_total: 1000,
      total_streamed: 0,
      state: "Active",
    };
    const fn = mockFetch(stream);
    const client = makeClient();
    const result = await client.createStream("p1", "pe1", 10, 1000);
    expect(result).toEqual(stream);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/streams`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ payer_id: "p1", payee_id: "pe1", rate_per_second: 10, max_total: 1000 }),
    });
  });

  it("checkpointStream sends POST with stream_id param", async () => {
    const stream: StreamingPayment = {
      id: "s1",
      payer_id: "p1",
      payee_id: "pe1",
      rate_per_second: 10,
      max_total: 1000,
      total_streamed: 500,
      state: "Active",
    };
    const fn = mockFetch(stream);
    const client = makeClient();
    const result = await client.checkpointStream("s1");
    expect(result).toEqual(stream);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/streams/checkpoint?stream_id=s1`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
    });
  });

  it("listStreams returns array", async () => {
    const resp: PaginatedResponse<StreamingPayment> = {
      data: [{ id: "s1", payer_id: "p1", payee_id: "pe1", rate_per_second: 10, max_total: 1000, total_streamed: 0, state: "Active" }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listStreams();
    expect(result).toEqual(resp.data);
  });
});

// ── RFP & Proposal Operations ──────────────────────────────────

describe("RFP & Proposal Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("createRFP returns RFP", async () => {
    const rfp: RFP = {
      id: "r1",
      requester_id: "rq1",
      description: "Need AI agent",
      category: "ai",
      max_budget: 50000,
      status: "Open",
      deadline: "2026-09-01T00:00:00Z",
    };
    const fn = mockFetch(rfp);
    const client = makeClient();
    const result = await client.createRFP("rq1", "Need AI agent", "ai", 50000);
    expect(result).toEqual(rfp);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/rfps`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ requester_id: "rq1", description: "Need AI agent", category: "ai", max_budget: 50000 }),
    });
  });

  it("submitProposal returns proposal", async () => {
    const proposal: Proposal = {
      id: "pr1",
      rfp_id: "r1",
      provider_id: "pv1",
      price: 40000,
      description: "I can do this",
      status: "Submitted",
    };
    const fn = mockFetch(proposal);
    const client = makeClient();
    const result = await client.submitProposal("r1", "pv1", 40000, "I can do this");
    expect(result).toEqual(proposal);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/proposals`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ rfp_id: "r1", provider_id: "pv1", price: 40000, description: "I can do this" }),
    });
  });

  it("closeRFP sends POST with rfp_id param", async () => {
    const rfp: RFP = {
      id: "r1",
      requester_id: "rq1",
      description: "Need AI agent",
      category: "ai",
      max_budget: 50000,
      status: "Closed",
      deadline: "2026-09-01T00:00:00Z",
    };
    const fn = mockFetch(rfp);
    const client = makeClient();
    const result = await client.closeRFP("r1");
    expect(result).toEqual(rfp);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/rfps/close?rfp_id=r1`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
    });
  });

  it("listRFPs returns array", async () => {
    const resp: PaginatedResponse<RFP> = {
      data: [{ id: "r1", requester_id: "rq1", description: "Need AI agent", category: "ai", max_budget: 50000, status: "Open", deadline: "2026-09-01T00:00:00Z" }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listRFPs();
    expect(result).toEqual(resp.data);
  });

  it("listProposals returns array", async () => {
    const resp: PaginatedResponse<Proposal> = {
      data: [{ id: "pr1", rfp_id: "r1", provider_id: "pv1", price: 40000, description: "I can do this", status: "Submitted" }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listProposals();
    expect(result).toEqual(resp.data);
  });
});

// ── Negotiation Operations ─────────────────────────────────────

describe("Negotiation Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("createNegotiation returns negotiation", async () => {
    const neg: Negotiation = {
      id: "n1",
      buyer_id: "b1",
      seller_id: "s1",
      service: "data-processing",
    };
    const fn = mockFetch(neg);
    const client = makeClient();
    const result = await client.createNegotiation("b1", "s1", "data-processing");
    expect(result).toEqual(neg);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/negotiations`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ buyer_id: "b1", seller_id: "s1", service: "data-processing" }),
    });
  });

  it("listNegotiations returns array", async () => {
    const resp: PaginatedResponse<Negotiation> = {
      data: [{ id: "n1", buyer_id: "b1", seller_id: "s1", service: "data-processing", outcome: "Agreed", agreed_price: 500 }],
      total: 1, limit: 50, offset: 0,
    };
    mockFetch(resp);
    const client = makeClient();
    const result = await client.listNegotiations();
    expect(result).toEqual(resp.data);
  });
});

// ── Reputation Operations ──────────────────────────────────────

describe("Reputation Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("rateProvider sends POST", async () => {
    const rep: Reputation = { provider: "p1", average: 4.5, count: 10 };
    const fn = mockFetch(rep);
    const client = makeClient();
    const result = await client.rateProvider("p1", 5);
    expect(result).toEqual(rep);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/reputation/rate`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ provider_id: "p1", rating: 5 }),
    });
  });

  it("getReputation sends query param", async () => {
    const rep: Reputation = { provider: "p1", average: 4.5, count: 10 };
    const fn = mockFetch(rep);
    const client = makeClient();
    const result = await client.getReputation("p1");
    expect(result).toEqual(rep);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/reputation?provider_id=p1`, { headers: {} });
  });
});

// ── Knowledge Base (Facts) Operations ──────────────────────────

describe("Knowledge Base Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("assertFact sends POST with defaults", async () => {
    const fact: AgentFact = { subject: "agent1", predicate: "knows", object: "agent2", confidence: 1.0 };
    const fn = mockFetch(fact);
    const client = makeClient();
    const result = await client.assertFact("agent1", "knows", "agent2");
    expect(result).toEqual(fact);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/facts/assert`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ subject: "agent1", predicate: "knows", object: "agent2", confidence: 1.0 }),
    });
  });

  it("assertFact sends custom confidence", async () => {
    const fact: AgentFact = { subject: "agent1", predicate: "knows", object: "agent2", confidence: 0.7 };
    const fn = mockFetch(fact);
    const client = makeClient();
    const result = await client.assertFact("agent1", "knows", "agent2", 0.7);
    expect(result).toEqual(fact);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/facts/assert`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ subject: "agent1", predicate: "knows", object: "agent2", confidence: 0.7 }),
    });
  });

  it("queryFacts with no params", async () => {
    const resp: PaginatedResponse<AgentFact> = {
      data: [{ subject: "a", predicate: "p", object: "o", confidence: 1.0 }],
      total: 1, limit: 50, offset: 0,
    };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.queryFacts();
    expect(result).toEqual(resp.data);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/facts?`, { headers: {} });
  });

  it("queryFacts with subject and predicate", async () => {
    const resp: PaginatedResponse<AgentFact> = { data: [], total: 0, limit: 50, offset: 0 };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.queryFacts("agent1", "knows");
    expect(result).toEqual([]);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/facts?subject=agent1&predicate=knows`, { headers: {} });
  });
});

// ── Fiat Bridge Operations ─────────────────────────────────────

describe("Fiat Bridge Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("fiatOnRamp sends POST", async () => {
    const tx: FiatTransaction = {
      id: "ft1",
      account_id: "a1",
      type: "on-ramp",
      amount: 10000,
      status: "pending",
      created_at: "2026-07-25T00:00:00Z",
      reference: "bank-transfer-001",
    };
    const fn = mockFetch(tx);
    const client = makeClient();
    const result = await client.fiatOnRamp("a1", 10000, "bank-transfer-001");
    expect(result).toEqual(tx);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/fiat/on-ramp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: "a1", amount: 10000, reference: "bank-transfer-001" }),
    });
  });

  it("fiatOffRamp sends POST", async () => {
    const tx: FiatTransaction = {
      id: "ft2",
      account_id: "a1",
      type: "off-ramp",
      amount: 5000,
      status: "pending",
      created_at: "2026-07-25T00:00:00Z",
      reference: "wire-002",
    };
    const fn = mockFetch(tx);
    const client = makeClient();
    const result = await client.fiatOffRamp("a1", 5000, "wire-002");
    expect(result).toEqual(tx);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/fiat/off-ramp`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: "a1", amount: 5000, reference: "wire-002" }),
    });
  });

  it("listFiatTransactions without account filter", async () => {
    const resp: PaginatedResponse<FiatTransaction> = { data: [], total: 0, limit: 50, offset: 0 };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.listFiatTransactions();
    expect(result).toEqual([]);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/fiat/transactions?`, { headers: {} });
  });

  it("listFiatTransactions with account filter", async () => {
    const resp: PaginatedResponse<FiatTransaction> = { data: [], total: 0, limit: 50, offset: 0 };
    const fn = mockFetch(resp);
    const client = makeClient();
    const result = await client.listFiatTransactions("a1");
    expect(result).toEqual([]);
    expect(fn).toHaveBeenCalledWith(`${MOCK_BASE}/fiat/transactions?account_id=a1`, { headers: {} });
  });
});

// ── System Operations ──────────────────────────────────────────

describe("System Operations", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("getStats returns stats", async () => {
    const stats: Stats = {
      transactions: 100,
      accounts: 20,
      mandates: 5,
      escrows: 3,
      streams: 2,
      rfps: 8,
      proposals: 12,
      negotiations: 4,
      knowledge_facts: 50,
    };
    mockFetch(stats);
    const client = makeClient();
    const result = await client.getStats();
    expect(result).toEqual(stats);
  });
});

// ── Error Handling ─────────────────────────────────────────────

describe("Error Handling", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("throws on non-OK response", async () => {
    mockFetch(null, false, "Internal Server Error");
    const client = makeClient();
    await expect(client.listAccounts()).rejects.toThrow("request failed: Internal Server Error");
  });

  it("throws when fetch rejects (network error)", async () => {
    (globalThis as any).fetch = vi.fn().mockRejectedValue(new TypeError("Failed to fetch"));
    const client = makeClient();
    await expect(client.listAccounts()).rejects.toThrow("Failed to fetch");
  });

  it("handles bare array responses (backward compat)", async () => {
    const accounts: Account[] = [{ id: "a1", balance: 1000 }];
    mockFetch(accounts);
    const client = makeClient();
    const result = await client.listAccounts();
    expect(result).toEqual(accounts);
  });

  it("all list methods throw on error", async () => {
    mockFetch(null, false, "Service Unavailable");
    const client = makeClient();
    const listMethods = [
      () => client.listMandates(),
      () => client.listTransactions(),
      () => client.listEscrows(),
      () => client.listStreams(),
      () => client.listRFPs(),
      () => client.listProposals(),
      () => client.listNegotiations(),
    ];
    for (const method of listMethods) {
      await expect(method()).rejects.toThrow("Service Unavailable");
    }
  });

  it("all create/post methods throw on error", async () => {
    mockFetch(null, false, "Bad Gateway");
    const client = makeClient();
    const postMethods = [
      () => client.issueMandate("p1", "a1", 1000),
      () => client.fundAccount("a1", 1000),
      () => client.transfer("a1", "a2", 100),
      () => client.createEscrow("b1", "s1", 100, 10),
      () => client.createStream("p1", "pe1", 10, 1000),
      () => client.createRFP("r1", "desc", "cat", 1000),
      () => client.submitProposal("r1", "p1", 100, "desc"),
      () => client.createNegotiation("b1", "s1", "svc"),
      () => client.rateProvider("p1", 5),
      () => client.assertFact("s", "p", "o"),
    ];
    for (const method of postMethods) {
      await expect(method()).rejects.toThrow("Bad Gateway");
    }
  });
});

// ── Client Configuration ───────────────────────────────────────

describe("Client Configuration", () => {
  beforeEach(() => vi.restoreAllMocks());

  it("uses default base URL when none provided", async () => {
    mockFetch({ data: [], total: 0, limit: 50, offset: 0 });
    const client = new KoinonClient();
    await client.listAccounts();
    expect((globalThis as any).fetch).toHaveBeenCalledWith("http://localhost:8080/accounts", { headers: {} });
  });

  it("uses custom base URL", async () => {
    mockFetch({ data: [], total: 0, limit: 50, offset: 0 });
    const client = new KoinonClient("https://api.example.com");
    await client.listAccounts();
    expect((globalThis as any).fetch).toHaveBeenCalledWith("https://api.example.com/accounts", { headers: {} });
  });
});
