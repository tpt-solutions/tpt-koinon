import { useEffect, useState } from "react";
import { api, type Mandate } from "../api.ts";
import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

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

export default function MandatesPage() {
  const [mandates, setMandates] = useState<Mandate[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [principalId, setPrincipalId] = useState("");
  const [agentId, setAgentId] = useState("");
  const [maxSpend, setMaxSpend] = useState("");
  const [revokeId, setRevokeId] = useState("");
  const [issuing, setIssuing] = useState(false);
  const [revoking, setRevoking] = useState(false);

  useEffect(() => {
    api
      .listMandates()
      .then(setMandates)
      .catch((e) => setError(parseError(e)))
      .finally(() => setLoading(false));
  }, []);

  async function handleIssue() {
    if (!principalId || !agentId || !maxSpend) return;
    setIssuing(true);
    try {
      const m = await api.issueMandate(principalId, agentId, Number(maxSpend));
      setMandates((prev) => [...prev, m]);
      setPrincipalId("");
      setAgentId("");
      setMaxSpend("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setIssuing(false);
    }
  }

  async function handleRevoke() {
    if (!revokeId) return;
    if (!window.confirm("Are you sure you want to revoke this mandate?")) return;
    setRevoking(true);
    try {
      await api.revokeMandate(revokeId);
      setRevokeId("");
      const data = await api.listMandates();
      setMandates(data);
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setRevoking(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Mandates</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="mandate-principal" style={labelStyle}>Principal ID</label>
          <input id="mandate-principal" value={principalId} onChange={(e) => setPrincipalId(e.target.value)} placeholder="Principal ID" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="mandate-agent" style={labelStyle}>Agent ID</label>
          <input id="mandate-agent" value={agentId} onChange={(e) => setAgentId(e.target.value)} placeholder="Agent ID" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="mandate-max-spend" style={labelStyle}>Max Spend</label>
          <input id="mandate-max-spend" value={maxSpend} onChange={(e) => setMaxSpend(e.target.value)} placeholder="Max Spend" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <button onClick={handleIssue} disabled={issuing} style={{ ...btnStyle, background: "#2563eb", opacity: issuing ? 0.6 : 1 }}>
          {issuing ? "Issuing..." : "Issue Mandate"}
        </button>
      </div>

      <div style={{ ...cardStyle, display: "flex", gap: 8, alignItems: "flex-end" }}>
        <div>
          <label htmlFor="mandate-revoke" style={labelStyle}>Mandate ID to revoke</label>
          <input id="mandate-revoke" value={revokeId} onChange={(e) => setRevokeId(e.target.value)} placeholder="Mandate ID to revoke" style={{ ...inputStyle, width: 280 }} aria-required="true" />
        </div>
        <button onClick={handleRevoke} disabled={revoking} style={{ ...btnStyle, background: "#dc2626", opacity: revoking ? 0.6 : 1 }}>
          {revoking ? "Revoking..." : "Revoke Mandate"}
        </button>
      </div>

      <Table
        columns={[
          { key: "id", header: "ID", render: (m) => <Id value={m.id} /> },
          { key: "principal", header: "Principal", render: (m) => <Id value={m.principal_id} /> },
          { key: "agent", header: "Agent", render: (m) => <Id value={m.agent_id} /> },
          { key: "budget", header: "Budget", render: (m) => <Koin amount={m.max_spend} /> },
          { key: "spent", header: "Spent", render: (m) => <Koin amount={m.spent} /> },
          { key: "status", header: "Status", render: (m) => <Badge value={m.status} /> },
        ]}
        data={mandates}
        empty="No mandates yet"
      />
    </>
  );
}
