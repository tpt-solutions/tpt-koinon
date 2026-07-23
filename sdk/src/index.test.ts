import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { KoinonClient } from "./index";

function mockFetchOnce(body: unknown, ok = true, statusText = "Error") {
  return vi.fn().mockResolvedValue({
    ok,
    statusText,
    json: async () => body,
  });
}

describe("KoinonClient", () => {
  const baseUrl = "http://localhost:9999";
  let client: KoinonClient;

  beforeEach(() => {
    client = new KoinonClient(baseUrl);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("defaults to localhost:8080 when no baseUrl is given", async () => {
    const fetchMock = mockFetchOnce({ id: "acc_1", balance: 0 });
    vi.stubGlobal("fetch", fetchMock);

    await new KoinonClient().createAccount();

    expect(fetchMock).toHaveBeenCalledWith(
      "http://localhost:8080/accounts",
      expect.objectContaining({ method: "POST" }),
    );
  });

  it("createAccount posts to /accounts and returns the account", async () => {
    const account = { id: "acc_1", balance: 0 };
    const fetchMock = mockFetchOnce(account);
    vi.stubGlobal("fetch", fetchMock);

    const result = await client.createAccount();

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/accounts`, { method: "POST" });
    expect(result).toEqual(account);
  });

  it("fundAccount sends the account id and amount as JSON", async () => {
    const account = { id: "acc_1", balance: 500 };
    const fetchMock = mockFetchOnce(account);
    vi.stubGlobal("fetch", fetchMock);

    const result = await client.fundAccount("acc_1", 500);

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/accounts/fund`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ account_id: "acc_1", amount: 500 }),
    });
    expect(result).toEqual(account);
  });

  it("getBalance issues a GET with the account id in the query string", async () => {
    const account = { id: "acc_1", balance: 42 };
    const fetchMock = mockFetchOnce(account);
    vi.stubGlobal("fetch", fetchMock);

    const result = await client.getBalance("acc_1");

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/accounts/balance?account_id=acc_1`);
    expect(result).toEqual(account);
  });

  it("queryFacts omits unset filters from the query string", async () => {
    const facts = [{ subject: "a", predicate: "b", object: "c", confidence: 1 }];
    const fetchMock = mockFetchOnce(facts);
    vi.stubGlobal("fetch", fetchMock);

    const result = await client.queryFacts();

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/facts?`);
    expect(result).toEqual(facts);
  });

  it("queryFacts includes only the filters that are set", async () => {
    const facts: unknown[] = [];
    const fetchMock = mockFetchOnce(facts);
    vi.stubGlobal("fetch", fetchMock);

    await client.queryFacts("agent_1");

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/facts?subject=agent_1`);
  });

  it("throws a descriptive error when the response is not ok", async () => {
    const fetchMock = mockFetchOnce({}, false, "Internal Server Error");
    vi.stubGlobal("fetch", fetchMock);

    await expect(client.createAccount()).rejects.toThrow(
      "createAccount failed: Internal Server Error",
    );
  });

  it("getStats fetches system stats", async () => {
    const stats = {
      transactions: 1,
      accounts: 2,
      mandates: 0,
      escrows: 0,
      streams: 0,
      rfps: 0,
      proposals: 0,
      negotiations: 0,
      knowledge_facts: 0,
    };
    const fetchMock = mockFetchOnce(stats);
    vi.stubGlobal("fetch", fetchMock);

    const result = await client.getStats();

    expect(fetchMock).toHaveBeenCalledWith(`${baseUrl}/stats`);
    expect(result).toEqual(stats);
  });
});
