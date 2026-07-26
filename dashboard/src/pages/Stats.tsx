import { useEffect, useState } from "react";
import { api, type Stats } from "../api.ts";
import { PageTitle } from "../components/Table.tsx";

export default function StatsPage() {
  const [stats, setStats] = useState<Stats | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getStats()
      .then(setStats)
      .catch((e) => setError(String(e)));
  }, []);

  if (error) {
    return (
      <>
        <PageTitle>Dashboard</PageTitle>
        <div role="alert" style={{
          padding: 16,
          background: "#1e293b",
          borderRadius: 8,
          border: "1px solid #334155",
        }}>
          <p style={{ color: "#ef4444", marginBottom: 8 }}>Could not connect to API</p>
          <p style={{ color: "#64748b", fontSize: 13 }}>
            Start the Go API server: <code style={{ color: "#38bdf8" }}>go run ./control-plane/cmd/api</code>
          </p>
        </div>
      </>
    );
  }

  if (!stats) {
    return <p style={{ color: "#64748b" }}>Loading...</p>;
  }

  return (
    <>
      <PageTitle>Dashboard</PageTitle>
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(180px, 1fr))", gap: 12 }}>
        {[
          { label: "Accounts", value: stats.accounts },
          { label: "Transactions", value: stats.transactions },
          { label: "Mandates", value: stats.mandates },
          { label: "Escrows", value: stats.escrows },
          { label: "Streams", value: stats.streams },
          { label: "RFPs", value: stats.rfps },
          { label: "Proposals", value: stats.proposals },
          { label: "Negotiations", value: stats.negotiations },
          { label: "Knowledge Facts", value: stats.knowledge_facts },
        ].map((s) => (
          <div
            key={s.label}
            style={{
              padding: 16,
              background: "#1e293b",
              borderRadius: 8,
              border: "1px solid #334155",
            }}
          >
            <div style={{ fontSize: 24, fontWeight: 700, color: "#38bdf8" }}>{s.value}</div>
            <div style={{ fontSize: 12, color: "#64748b", marginTop: 4 }}>{s.label}</div>
          </div>
        ))}
      </div>
    </>
  );
}
