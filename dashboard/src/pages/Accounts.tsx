import { useEffect, useState } from "react";
import { api, type Account } from "../api.ts";
import { PageTitle, Table, Koin, Id } from "../components/Table.tsx";

const cardStyle: React.CSSProperties = {
  padding: 20,
  background: "#1e293b",
  borderRadius: 8,
  border: "1px solid #334155",
  marginBottom: 16,
};

const inputStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#0f172a",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
};

const labelStyle: React.CSSProperties = {
  fontSize: 12,
  color: "#94a3b8",
  marginBottom: 2,
  display: "block",
};

const btnStyle: React.CSSProperties = {
  padding: "8px 16px",
  color: "#fff",
  border: "none",
  borderRadius: 6,
  cursor: "pointer",
  fontSize: 13,
  fontWeight: 600,
};

function parseError(e: unknown): string {
  if (e instanceof Error) {
    try {
      const body = JSON.parse(e.message);
      if (body.error) return body.error;
    } catch {}
    return e.message;
  }
  return String(e);
}

export default function AccountsPage() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [fundId, setFundId] = useState("");
  const [fundAmount, setFundAmount] = useState("");
  const [creating, setCreating] = useState(false);
  const [funding, setFunding] = useState(false);

  // Transfer form
  const [fromId, setFromId] = useState("");
  const [toId, setToId] = useState("");
  const [transferAmount, setTransferAmount] = useState("");
  const [transferring, setTransferring] = useState(false);

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const data = await api.listAccounts();
      setAccounts(data);
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setLoading(false);
    }
  }

  async function handleCreate() {
    setCreating(true);
    try {
      const account = await api.createAccount();
      setAccounts((prev) => [...prev, account]);
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setCreating(false);
    }
  }

  async function handleFund() {
    if (!fundId || !fundAmount) return;
    setFunding(true);
    try {
      await api.fundAccount(fundId, Number(fundAmount));
      setFundId("");
      setFundAmount("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setFunding(false);
    }
  }

  async function handleTransfer() {
    if (!fromId || !toId || !transferAmount) return;
    setTransferring(true);
    try {
      await api.transfer(fromId, toId, Number(transferAmount));
      setFromId("");
      setToId("");
      setTransferAmount("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setTransferring(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Accounts</PageTitle>
      <div style={{ ...cardStyle, display: "flex", gap: 8, alignItems: "flex-end" }}>
        <button onClick={handleCreate} disabled={creating} style={{ ...btnStyle, background: "#2563eb", opacity: creating ? 0.6 : 1 }}>
          {creating ? "Creating..." : "Create Account"}
        </button>
        <div>
          <label htmlFor="fund-id" style={labelStyle}>Account ID</label>
          <input id="fund-id" value={fundId} onChange={(e) => setFundId(e.target.value)} placeholder="Account ID" style={{ ...inputStyle, width: 280 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="fund-amount" style={labelStyle}>Amount</label>
          <input id="fund-amount" value={fundAmount} onChange={(e) => setFundAmount(e.target.value)} placeholder="Amount" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <button onClick={handleFund} disabled={funding} style={{ ...btnStyle, background: "#16a34a", opacity: funding ? 0.6 : 1 }}>
          {funding ? "Funding..." : "Fund"}
        </button>
      </div>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="transfer-from" style={labelStyle}>From Account</label>
          <input id="transfer-from" value={fromId} onChange={(e) => setFromId(e.target.value)} placeholder="From Account" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="transfer-to" style={labelStyle}>To Account</label>
          <input id="transfer-to" value={toId} onChange={(e) => setToId(e.target.value)} placeholder="To Account" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="transfer-amount" style={labelStyle}>Amount</label>
          <input id="transfer-amount" value={transferAmount} onChange={(e) => setTransferAmount(e.target.value)} placeholder="Amount" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <button onClick={handleTransfer} disabled={transferring} style={{ ...btnStyle, background: "#7c3aed", opacity: transferring ? 0.6 : 1 }}>
          {transferring ? "Transferring..." : "Transfer"}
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
