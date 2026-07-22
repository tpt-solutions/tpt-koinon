import { useEffect, useState } from "react";
import { api, type AgentFact } from "../api.ts";
import { PageTitle, Table, Id } from "../components/Table.tsx";

export default function KnowledgePage() {
  const [facts, setFacts] = useState<AgentFact[]>([]);
  const [loading, setLoading] = useState(true);
  const [subject, setSubject] = useState("");
  const [predicate, setPredicate] = useState("");

  async function load() {
    setLoading(true);
    try {
      const data = await api.queryFacts(subject || undefined, predicate || undefined);
      setFacts(data);
    } catch {
      setFacts([]);
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
  }, []);

  return (
    <>
      <PageTitle>Knowledge Base (tpt-eve)</PageTitle>
      <div style={{ display: "flex", gap: 8, marginBottom: 16 }}>
        <input
          value={subject}
          onChange={(e) => setSubject(e.target.value)}
          placeholder="Subject filter"
          style={inputStyle}
        />
        <input
          value={predicate}
          onChange={(e) => setPredicate(e.target.value)}
          placeholder="Predicate filter"
          style={inputStyle}
        />
        <button onClick={load} style={btnStyle}>Query</button>
      </div>
      {loading ? (
        <p style={{ color: "#64748b" }}>Loading...</p>
      ) : (
        <Table
          columns={[
            { key: "subject", header: "Subject", render: (f: AgentFact) => <Id value={f.subject} /> },
            { key: "predicate", header: "Predicate", render: (f: AgentFact) => f.predicate },
            { key: "object", header: "Object", render: (f: AgentFact) => f.object },
            { key: "confidence", header: "Confidence", render: (f: AgentFact) => f.confidence.toFixed(2) },
          ]}
          data={facts}
          empty="No facts found. Use the CLI to register agents."
        />
      )}
    </>
  );
}

const inputStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#1e293b",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
  flex: 1,
};

const btnStyle: React.CSSProperties = {
  padding: "6px 16px",
  background: "#2563eb",
  color: "#fff",
  border: "none",
  borderRadius: 6,
  cursor: "pointer",
  fontSize: 13,
};
