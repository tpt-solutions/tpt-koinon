import { useEffect, useState } from "react";
import { api, type FiatTransaction, type Account } from "../api.ts";
import { PageTitle, Table, Id } from "../components/Table.tsx";

export default function FiatPage() {
  const [transactions, setTransactions] = useState<FiatTransaction[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [accountId, setAccountId] = useState("");
  const [amount, setAmount] = useState("");
  const [reference, setReference] = useState("");

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const [txns, accts] = await Promise.all([
        api.listFiatTransactions(),
        api.listAccounts(),
      ]);
      setTransactions(txns);
      setAccounts(accts);
    } catch {
      // API may not be running
    } finally {
      setLoading(false);
    }
  }

  async function handleOnRamp() {
    if (!accountId || !amount) return;
    await api.fiatOnRamp(accountId, Number(amount), reference || `deposit-${Date.now()}`);
    setAmount("");
    setReference("");
    load();
  }

  async function handleOffRamp() {
    if (!accountId || !amount) return;
    await api.fiatOffRamp(accountId, Number(amount), reference || `withdrawal-${Date.now()}`);
    setAmount("");
    setReference("");
    load();
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Fiat Bridge</PageTitle>
      <div style={{
        display: "grid",
        gridTemplateColumns: "1fr 1fr",
        gap: 16,
        marginBottom: 24,
      }}>
        <div style={cardStyle}>
          <div style={{ fontSize: 14, fontWeight: 600, color: "#22c55e", marginBottom: 12 }}>On-Ramp (Fiat → Koin)</div>
          <select value={accountId} onChange={(e) => setAccountId(e.target.value)} style={selectStyle}>
            <option value="">Select account</option>
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>{a.id.slice(0, 8)}… ({a.balance.toLocaleString()} K)</option>
            ))}
          </select>
          <input value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="Amount (Koin)" type="number" style={inputStyle} />
          <input value={reference} onChange={(e) => setReference(e.target.value)} placeholder="Reference (optional)" style={inputStyle} />
          <button onClick={handleOnRamp} style={{ ...btnStyle, background: "#16a34a" }}>Deposit</button>
        </div>
        <div style={cardStyle}>
          <div style={{ fontSize: 14, fontWeight: 600, color: "#ef4444", marginBottom: 12 }}>Off-Ramp (Koin → Fiat)</div>
          <select value={accountId} onChange={(e) => setAccountId(e.target.value)} style={selectStyle}>
            <option value="">Select account</option>
            {accounts.map((a) => (
              <option key={a.id} value={a.id}>{a.id.slice(0, 8)}… ({a.balance.toLocaleString()} K)</option>
            ))}
          </select>
          <input value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="Amount (Koin)" type="number" style={inputStyle} />
          <input value={reference} onChange={(e) => setReference(e.target.value)} placeholder="Reference (optional)" style={inputStyle} />
          <button onClick={handleOffRamp} style={{ ...btnStyle, background: "#dc2626" }}>Withdraw</button>
        </div>
      </div>

      <h2 style={{ fontSize: 16, fontWeight: 600, marginBottom: 12, color: "#f1f5f9" }}>Transaction History</h2>
      <Table
        columns={[
          { key: "id", header: "ID", render: (ft) => <Id value={ft.id} /> },
          { key: "account_id", header: "Account", render: (ft) => <Id value={ft.account_id} /> },
          { key: "type", header: "Type", render: (ft) => (
            <span style={{ color: ft.type === "on-ramp" ? "#22c55e" : "#ef4444", fontWeight: 600, fontSize: 12 }}>
              {ft.type === "on-ramp" ? "↓ Deposit" : "↑ Withdrawal"}
            </span>
          )},
          { key: "amount", header: "Amount", render: (ft) => <span style={{ fontVariantNumeric: "tabular-nums" }}>{ft.amount.toLocaleString()} K</span> },
          { key: "status", header: "Status", render: (ft) => (
            <span style={{ color: "#22c55e", fontSize: 12, fontWeight: 600 }}>{ft.status}</span>
          )},
          { key: "reference", header: "Reference", render: (ft) => <span style={{ color: "#64748b", fontSize: 12 }}>{ft.reference}</span> },
          { key: "created_at", header: "Time", render: (ft) => <span style={{ color: "#64748b", fontSize: 12 }}>{new Date(ft.created_at).toLocaleString()}</span> },
        ]}
        data={transactions}
        empty="No fiat transactions yet"
      />
    </>
  );
}

const cardStyle: React.CSSProperties = {
  padding: 20,
  background: "#1e293b",
  borderRadius: 8,
  border: "1px solid #334155",
  display: "flex",
  flexDirection: "column",
  gap: 8,
};

const inputStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#0f172a",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
};

const selectStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#0f172a",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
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
