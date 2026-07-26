import { useEffect, useState } from "react";
import { api, type Negotiation } from "../api.ts";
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

export default function NegotiationsPage() {
  const [negotiations, setNegotiations] = useState<Negotiation[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Create form
  const [buyerId, setBuyerId] = useState("");
  const [sellerId, setSellerId] = useState("");
  const [service, setService] = useState("");

  // Conclude form
  const [concludeId, setConcludeId] = useState("");
  const [outcome, setOutcome] = useState("Agreed");
  const [agreedPrice, setAgreedPrice] = useState("");

  const [creating, setCreating] = useState(false);
  const [concluding, setConcluding] = useState(false);

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const data = await api.listNegotiations();
      setNegotiations(data);
    } catch {
      // API may not be running
    } finally {
      setLoading(false);
    }
  }

  async function handleCreate() {
    if (!buyerId || !sellerId || !service) return;
    setCreating(true);
    try {
      const n = await api.createNegotiation(buyerId, sellerId, service);
      setNegotiations((prev) => [...prev, n]);
      setBuyerId("");
      setSellerId("");
      setService("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setCreating(false);
    }
  }

  async function handleConclude() {
    if (!concludeId) return;
    setConcluding(true);
    try {
      await api.concludeNegotiation(concludeId, outcome, agreedPrice ? Number(agreedPrice) : undefined);
      setConcludeId("");
      setAgreedPrice("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setConcluding(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Negotiations</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="neg-buyer" style={labelStyle}>Buyer ID</label>
          <input id="neg-buyer" value={buyerId} onChange={(e) => setBuyerId(e.target.value)} placeholder="Buyer ID" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="neg-seller" style={labelStyle}>Seller ID</label>
          <input id="neg-seller" value={sellerId} onChange={(e) => setSellerId(e.target.value)} placeholder="Seller ID" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="neg-service" style={labelStyle}>Service</label>
          <input id="neg-service" value={service} onChange={(e) => setService(e.target.value)} placeholder="Service" style={{ ...inputStyle, flex: 1, minWidth: 150 }} aria-required="true" />
        </div>
        <button onClick={handleCreate} disabled={creating} style={{ ...btnStyle, background: "#2563eb", opacity: creating ? 0.6 : 1 }}>
          {creating ? "Creating..." : "Create Negotiation"}
        </button>
      </div>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="neg-conclude-id" style={labelStyle}>Negotiation ID</label>
          <input id="neg-conclude-id" value={concludeId} onChange={(e) => setConcludeId(e.target.value)} placeholder="Negotiation ID" style={{ ...inputStyle, width: 280 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="neg-outcome" style={labelStyle}>Outcome</label>
          <select id="neg-outcome" value={outcome} onChange={(e) => setOutcome(e.target.value)} style={inputStyle}>
            <option value="Agreed">Agreed</option>
            <option value="TimedOut">TimedOut</option>
            <option value="Aborted">Aborted</option>
          </select>
        </div>
        <div>
          <label htmlFor="neg-price" style={labelStyle}>Agreed Price (optional)</label>
          <input id="neg-price" value={agreedPrice} onChange={(e) => setAgreedPrice(e.target.value)} placeholder="Agreed Price (optional)" type="number" style={{ ...inputStyle, width: 160 }} />
        </div>
        <button onClick={handleConclude} disabled={concluding} style={{ ...btnStyle, background: "#7c3aed", opacity: concluding ? 0.6 : 1 }}>
          {concluding ? "Concluding..." : "Conclude Negotiation"}
        </button>
      </div>

      <Table
        columns={[
          { key: "id", header: "ID", render: (n) => <Id value={n.id} /> },
          { key: "buyer", header: "Buyer", render: (n) => <Id value={n.buyer_id} /> },
          { key: "seller", header: "Seller", render: (n) => <Id value={n.seller_id} /> },
          { key: "service", header: "Service", render: (n) => n.service },
          { key: "outcome", header: "Outcome", render: (n) => n.outcome ? <Badge value={n.outcome} /> : <span style={{ color: "#64748b" }}>—</span> },
          { key: "price", header: "Price", render: (n) => n.agreed_price != null ? <Koin amount={n.agreed_price} /> : <span style={{ color: "#64748b" }}>—</span> },
        ]}
        data={negotiations}
        empty="No negotiations yet"
      />
    </>
  );
}
