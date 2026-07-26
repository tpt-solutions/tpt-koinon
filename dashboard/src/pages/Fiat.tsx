import { useEffect, useState } from "react";
import { api, type FiatTransaction, type Account } from "../api.ts";
import { PageTitle, Table, Id } from "../components/Table.tsx";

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

export default function FiatPage() {
  const [transactions, setTransactions] = useState<FiatTransaction[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [accountId, setAccountId] = useState("");
  const [amount, setAmount] = useState("");
  const [reference, setReference] = useState("");
  const [depositing, setDepositing] = useState(false);
  const [withdrawing, setWithdrawing] = useState(false);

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
    setDepositing(true);
    try {
      await api.fiatOnRamp(accountId, Number(amount), reference || `deposit-${Date.now()}`);
      setAmount("");
      setReference("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setDepositing(false);
    }
  }

  async function handleOffRamp() {
    if (!accountId || !amount) return;
    if (!window.confirm("Are you sure you want to withdraw this amount?")) return;
    setWithdrawing(true);
    try {
      await api.fiatOffRamp(accountId, Number(amount), reference || `withdrawal-${Date.now()}`);
      setAmount("");
      setReference("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setWithdrawing(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Fiat Bridge</PageTitle>
      {error && <p role="alert" style={{ color: "#ef4444", marginBottom: 8 }}>Error: {error}</p>}
      <div style={{
        display: "grid",
        gridTemplateColumns: "1fr 1fr",
        gap: 16,
        marginBottom: 24,
      }}>
        <div style={cardStyle}>
          <div style={{ fontSize: 14, fontWeight: 600, color: "#22c55e", marginBottom: 12 }}>On-Ramp (Fiat → Koin)</div>
          <div>
            <label htmlFor="fiat-onramp-account" style={labelStyle}>Account</label>
            <select id="fiat-onramp-account" value={accountId} onChange={(e) => setAccountId(e.target.value)} style={selectStyle} aria-required="true">
              <option value="">Select account</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>{a.id.slice(0, 8)}… ({a.balance.toLocaleString()} K)</option>
              ))}
            </select>
          </div>
          <div>
            <label htmlFor="fiat-onramp-amount" style={labelStyle}>Amount (Koin)</label>
            <input id="fiat-onramp-amount" value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="Amount (Koin)" type="number" style={inputStyle} aria-required="true" />
          </div>
          <div>
            <label htmlFor="fiat-onramp-ref" style={labelStyle}>Reference (optional)</label>
            <input id="fiat-onramp-ref" value={reference} onChange={(e) => setReference(e.target.value)} placeholder="Reference (optional)" style={inputStyle} />
          </div>
          <button onClick={handleOnRamp} disabled={depositing} style={{ ...btnStyle, background: "#16a34a", opacity: depositing ? 0.6 : 1 }}>
            {depositing ? "Depositing..." : "Deposit"}
          </button>
        </div>
        <div style={cardStyle}>
          <div style={{ fontSize: 14, fontWeight: 600, color: "#ef4444", marginBottom: 12 }}>Off-Ramp (Koin → Fiat)</div>
          <div>
            <label htmlFor="fiat-offramp-account" style={labelStyle}>Account</label>
            <select id="fiat-offramp-account" value={accountId} onChange={(e) => setAccountId(e.target.value)} style={selectStyle} aria-required="true">
              <option value="">Select account</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>{a.id.slice(0, 8)}… ({a.balance.toLocaleString()} K)</option>
              ))}
            </select>
          </div>
          <div>
            <label htmlFor="fiat-offramp-amount" style={labelStyle}>Amount (Koin)</label>
            <input id="fiat-offramp-amount" value={amount} onChange={(e) => setAmount(e.target.value)} placeholder="Amount (Koin)" type="number" style={inputStyle} aria-required="true" />
          </div>
          <div>
            <label htmlFor="fiat-offramp-ref" style={labelStyle}>Reference (optional)</label>
            <input id="fiat-offramp-ref" value={reference} onChange={(e) => setReference(e.target.value)} placeholder="Reference (optional)" style={inputStyle} />
          </div>
          <button onClick={handleOffRamp} disabled={withdrawing} style={{ ...btnStyle, background: "#dc2626", opacity: withdrawing ? 0.6 : 1 }}>
            {withdrawing ? "Withdrawing..." : "Withdraw"}
          </button>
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

const labelStyle: React.CSSProperties = {
  fontSize: 12,
  color: "#94a3b8",
  marginBottom: 2,
  display: "block",
};

const selectStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#0f172a",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
  width: "100%",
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
