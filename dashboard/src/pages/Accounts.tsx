import { useEffect, useState } from "react";
import { api, type Account } from "../api.ts";
import { PageTitle, Table, Koin, Id } from "../components/Table.tsx";

export default function AccountsPage() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [fundId, setFundId] = useState("");
  const [fundAmount, setFundAmount] = useState("");

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const data = await api.listAccounts();
      setAccounts(data);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function handleCreate() {
    const account = await api.createAccount();
    setAccounts((prev) => [...prev, account]);
  }

  async function handleFund() {
    if (!fundId || !fundAmount) return;
    await api.fundAccount(fundId, Number(fundAmount));
    setFundId("");
    setFundAmount("");
    load();
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Accounts</PageTitle>
      <div style={{ display: "flex", gap: 8, marginBottom: 16 }}>
        <button
          onClick={handleCreate}
          style={{ padding: "6px 16px", background: "#2563eb", color: "#fff", border: "none", borderRadius: 6, cursor: "pointer", fontSize: 13 }}
        >
          Create Account
        </button>
        <input
          value={fundId}
          onChange={(e) => setFundId(e.target.value)}
          placeholder="Account ID"
          style={{ padding: "6px 12px", background: "#1e293b", color: "#e2e8f0", border: "1px solid #334155", borderRadius: 6, fontSize: 13, width: 280 }}
        />
        <input
          value={fundAmount}
          onChange={(e) => setFundAmount(e.target.value)}
          placeholder="Amount"
          type="number"
          style={{ padding: "6px 12px", background: "#1e293b", color: "#e2e8f0", border: "1px solid #334155", borderRadius: 6, fontSize: 13, width: 120 }}
        />
        <button
          onClick={handleFund}
          style={{ padding: "6px 16px", background: "#16a34a", color: "#fff", border: "none", borderRadius: 6, cursor: "pointer", fontSize: 13 }}
        >
          Fund
        </button>
      </div>
      <Table
        columns={[
          { key: "id", header: "ID", render: (a) => <Id value={a.id} /> },
          { key: "balance", header: "Balance", render: (a) => <Koin amount={a.balance} /> },
        ]}
        data={accounts}
        empty="No accounts yet"
      />
    </>
  );
}
