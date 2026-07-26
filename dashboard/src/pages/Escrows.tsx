import { useEffect, useState } from "react";
import { api, type Escrow } from "../api.ts";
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

export default function EscrowsPage() {
  const [escrows, setEscrows] = useState<Escrow[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [buyerId, setBuyerId] = useState("");
  const [sellerId, setSellerId] = useState("");
  const [price, setPrice] = useState("");
  const [fee, setFee] = useState("");
  const [creating, setCreating] = useState(false);

  useEffect(() => {
    api
      .listEscrows()
      .then(setEscrows)
      .catch((e) => setError(parseError(e)))
      .finally(() => setLoading(false));
  }, []);

  async function load() {
    try {
      const data = await api.listEscrows();
      setEscrows(data);
    } catch {
      // API may not be running
    }
  }

  async function handleCreate() {
    if (!buyerId || !sellerId || !price) return;
    setCreating(true);
    try {
      const e = await api.createEscrow(buyerId, sellerId, Number(price), Number(fee) || 0);
      setEscrows((prev) => [...prev, e]);
      setBuyerId("");
      setSellerId("");
      setPrice("");
      setFee("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setCreating(false);
    }
  }

  async function handleRelease(id: string) {
    try {
      await api.releaseEscrow(id);
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    }
  }

  async function handleRefund(id: string) {
    if (!window.confirm("Are you sure you want to refund this escrow?")) return;
    try {
      await api.refundEscrow(id);
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Escrows</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="escrow-buyer" style={labelStyle}>Buyer ID</label>
          <input id="escrow-buyer" value={buyerId} onChange={(e) => setBuyerId(e.target.value)} placeholder="Buyer ID" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="escrow-seller" style={labelStyle}>Seller ID</label>
          <input id="escrow-seller" value={sellerId} onChange={(e) => setSellerId(e.target.value)} placeholder="Seller ID" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="escrow-price" style={labelStyle}>Price</label>
          <input id="escrow-price" value={price} onChange={(e) => setPrice(e.target.value)} placeholder="Price" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="escrow-fee" style={labelStyle}>Fee</label>
          <input id="escrow-fee" value={fee} onChange={(e) => setFee(e.target.value)} placeholder="Fee" type="number" style={{ ...inputStyle, width: 100 }} />
        </div>
        <button onClick={handleCreate} disabled={creating} style={{ ...btnStyle, background: "#2563eb", opacity: creating ? 0.6 : 1 }}>
          {creating ? "Creating..." : "Create Escrow"}
        </button>
      </div>

      <Table
        columns={[
          { key: "id", header: "ID", render: (e) => <Id value={e.id} /> },
          { key: "buyer", header: "Buyer", render: (e) => <Id value={e.buyer_id} /> },
          { key: "seller", header: "Seller", render: (e) => <Id value={e.seller_id} /> },
          { key: "price", header: "Price", render: (e) => <Koin amount={e.price} /> },
          { key: "fee", header: "Fee", render: (e) => <Koin amount={e.platform_fee} /> },
          { key: "state", header: "State", render: (e) => <Badge value={e.state} /> },
          { key: "actions", header: "", render: (e) => e.state === "Pending" ? (
            <div style={{ display: "flex", gap: 4 }}>
              <button onClick={() => handleRelease(e.id)} aria-label={`Release escrow ${e.id}`} style={{ ...btnStyle, background: "#16a34a", padding: "4px 10px", fontSize: 11 }}>Release</button>
              <button onClick={() => handleRefund(e.id)} aria-label={`Refund escrow ${e.id}`} style={{ ...btnStyle, background: "#dc2626", padding: "4px 10px", fontSize: 11 }}>Refund</button>
            </div>
          ) : null },
        ]}
        data={escrows}
        empty="No escrows yet"
      />
    </>
  );
}
