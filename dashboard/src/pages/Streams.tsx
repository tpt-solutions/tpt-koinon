import { useEffect, useState } from "react";
import { api, type StreamingPayment } from "../api.ts";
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

export default function StreamsPage() {
  const [streams, setStreams] = useState<StreamingPayment[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [payerId, setPayerId] = useState("");
  const [payeeId, setPayeeId] = useState("");
  const [rate, setRate] = useState("");
  const [max, setMax] = useState("");
  const [creating, setCreating] = useState(false);

  useEffect(() => {
    api
      .listStreams()
      .then(setStreams)
      .catch((e) => setError(parseError(e)))
      .finally(() => setLoading(false));
  }, []);

  async function load() {
    try {
      const data = await api.listStreams();
      setStreams(data);
    } catch {
      // API may not be running
    }
  }

  async function handleCreate() {
    if (!payerId || !payeeId || !rate || !max) return;
    setCreating(true);
    try {
      const s = await api.createStream(payerId, payeeId, Number(rate), Number(max));
      setStreams((prev) => [...prev, s]);
      setPayerId("");
      setPayeeId("");
      setRate("");
      setMax("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setCreating(false);
    }
  }

  async function handleCheckpoint(id: string) {
    try {
      await api.checkpointStream(id);
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Streaming Payments</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="stream-payer" style={labelStyle}>Payer ID</label>
          <input id="stream-payer" value={payerId} onChange={(e) => setPayerId(e.target.value)} placeholder="Payer ID" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="stream-payee" style={labelStyle}>Payee ID</label>
          <input id="stream-payee" value={payeeId} onChange={(e) => setPayeeId(e.target.value)} placeholder="Payee ID" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="stream-rate" style={labelStyle}>Rate/s</label>
          <input id="stream-rate" value={rate} onChange={(e) => setRate(e.target.value)} placeholder="Rate/s" type="number" style={{ ...inputStyle, width: 100 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="stream-max" style={labelStyle}>Max Total</label>
          <input id="stream-max" value={max} onChange={(e) => setMax(e.target.value)} placeholder="Max Total" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <button onClick={handleCreate} disabled={creating} style={{ ...btnStyle, background: "#2563eb", opacity: creating ? 0.6 : 1 }}>
          {creating ? "Creating..." : "Create Stream"}
        </button>
      </div>

      <Table
        columns={[
          { key: "id", header: "ID", render: (s) => <Id value={s.id} /> },
          { key: "payer", header: "Payer", render: (s) => <Id value={s.payer_id} /> },
          { key: "payee", header: "Payee", render: (s) => <Id value={s.payee_id} /> },
          { key: "rate", header: "Rate/s", render: (s) => <Koin amount={s.rate_per_second} /> },
          { key: "streamed", header: "Streamed", render: (s) => <Koin amount={s.total_streamed} /> },
          { key: "max", header: "Max", render: (s) => <Koin amount={s.max_total} /> },
          { key: "state", header: "State", render: (s) => <Badge value={s.state} /> },
          { key: "actions", header: "", render: (s) => s.state === "Active" ? (
            <button onClick={() => handleCheckpoint(s.id)} aria-label={`Checkpoint stream ${s.id}`} style={{ ...btnStyle, background: "#7c3aed", padding: "4px 10px", fontSize: 11 }}>Checkpoint</button>
          ) : null },
        ]}
        data={streams}
        empty="No streaming payments yet"
      />
    </>
  );
}
