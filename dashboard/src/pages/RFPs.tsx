import { useEffect, useState } from "react";
import { api, type RFP, type Proposal } from "../api.ts";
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

export default function RFPsPage() {
  const [rfps, setRfps] = useState<RFP[]>([]);
  const [proposals, setProposals] = useState<Proposal[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Create RFP form
  const [requesterId, setRequesterId] = useState("");
  const [description, setDescription] = useState("");
  const [category, setCategory] = useState("");
  const [maxBudget, setMaxBudget] = useState("");

  // Close RFP form
  const [closeId, setCloseId] = useState("");

  // Submit Proposal form
  const [rfpId, setRfpId] = useState("");
  const [providerId, setProviderId] = useState("");
  const [price, setPrice] = useState("");
  const [proposalDesc, setProposalDesc] = useState("");

  const [creatingRfp, setCreatingRfp] = useState(false);
  const [closingRfp, setClosingRfp] = useState(false);
  const [submittingProposal, setSubmittingProposal] = useState(false);

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const [r, p] = await Promise.all([api.listRFPs(), api.listProposals()]);
      setRfps(r);
      setProposals(p);
    } catch {
      // API may not be running
    } finally {
      setLoading(false);
    }
  }

  async function handleCreateRFP() {
    if (!requesterId || !description || !category || !maxBudget) return;
    setCreatingRfp(true);
    try {
      const rfp = await api.createRFP(requesterId, description, category, Number(maxBudget));
      setRfps((prev) => [...prev, rfp]);
      setRequesterId("");
      setDescription("");
      setCategory("");
      setMaxBudget("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setCreatingRfp(false);
    }
  }

  async function handleCloseRFP() {
    if (!closeId) return;
    if (!window.confirm("Are you sure you want to close this RFP?")) return;
    setClosingRfp(true);
    try {
      await api.closeRFP(closeId);
      setCloseId("");
      load();
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setClosingRfp(false);
    }
  }

  async function handleSubmitProposal() {
    if (!rfpId || !providerId || !price || !proposalDesc) return;
    setSubmittingProposal(true);
    try {
      const p = await api.submitProposal(rfpId, providerId, Number(price), proposalDesc);
      setProposals((prev) => [...prev, p]);
      setRfpId("");
      setProviderId("");
      setPrice("");
      setProposalDesc("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setSubmittingProposal(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>RFPs</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="rfp-requester" style={labelStyle}>Requester ID</label>
          <input id="rfp-requester" value={requesterId} onChange={(e) => setRequesterId(e.target.value)} placeholder="Requester ID" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="rfp-description" style={labelStyle}>Description</label>
          <input id="rfp-description" value={description} onChange={(e) => setDescription(e.target.value)} placeholder="Description" style={{ ...inputStyle, flex: 2, minWidth: 150 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="rfp-category" style={labelStyle}>Category</label>
          <input id="rfp-category" value={category} onChange={(e) => setCategory(e.target.value)} placeholder="Category" style={{ ...inputStyle, flex: 1, minWidth: 100 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="rfp-budget" style={labelStyle}>Max Budget</label>
          <input id="rfp-budget" value={maxBudget} onChange={(e) => setMaxBudget(e.target.value)} placeholder="Max Budget" type="number" style={{ ...inputStyle, width: 120 }} aria-required="true" />
        </div>
        <button onClick={handleCreateRFP} disabled={creatingRfp} style={{ ...btnStyle, background: "#2563eb", opacity: creatingRfp ? 0.6 : 1 }}>
          {creatingRfp ? "Creating..." : "Create RFP"}
        </button>
      </div>

      <div style={{ ...cardStyle, display: "flex", gap: 8, alignItems: "flex-end" }}>
        <div>
          <label htmlFor="rfp-close-id" style={labelStyle}>RFP ID to close</label>
          <input id="rfp-close-id" value={closeId} onChange={(e) => setCloseId(e.target.value)} placeholder="RFP ID to close" style={{ ...inputStyle, width: 280 }} aria-required="true" />
        </div>
        <button onClick={handleCloseRFP} disabled={closingRfp} style={{ ...btnStyle, background: "#dc2626", opacity: closingRfp ? 0.6 : 1 }}>
          {closingRfp ? "Closing..." : "Close RFP"}
        </button>
      </div>

      <div style={{ ...cardStyle, display: "flex", gap: 8, flexWrap: "wrap", alignItems: "flex-end" }}>
        <div>
          <label htmlFor="proposal-rfp-id" style={labelStyle}>RFP ID</label>
          <input id="proposal-rfp-id" value={rfpId} onChange={(e) => setRfpId(e.target.value)} placeholder="RFP ID" style={{ ...inputStyle, width: 140 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="proposal-provider" style={labelStyle}>Provider ID</label>
          <input id="proposal-provider" value={providerId} onChange={(e) => setProviderId(e.target.value)} placeholder="Provider ID" style={{ ...inputStyle, width: 140 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="proposal-price" style={labelStyle}>Price</label>
          <input id="proposal-price" value={price} onChange={(e) => setPrice(e.target.value)} placeholder="Price" type="number" style={{ ...inputStyle, width: 100 }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="proposal-desc" style={labelStyle}>Description</label>
          <input id="proposal-desc" value={proposalDesc} onChange={(e) => setProposalDesc(e.target.value)} placeholder="Description" style={{ ...inputStyle, flex: 1, minWidth: 120 }} aria-required="true" />
        </div>
        <button onClick={handleSubmitProposal} disabled={submittingProposal} style={{ ...btnStyle, background: "#16a34a", opacity: submittingProposal ? 0.6 : 1 }}>
          {submittingProposal ? "Submitting..." : "Submit Proposal"}
        </button>
      </div>

      <Table
        columns={[
          { key: "id", header: "ID", render: (r) => <Id value={r.id} /> },
          { key: "requester", header: "Requester", render: (r) => <Id value={r.requester_id} /> },
          { key: "category", header: "Category", render: (r) => r.category },
          { key: "budget", header: "Budget", render: (r) => <Koin amount={r.max_budget} /> },
          { key: "status", header: "Status", render: (r) => <Badge value={r.status} /> },
        ]}
        data={rfps}
        empty="No RFPs yet"
      />

      <PageTitle>Proposals</PageTitle>
      <Table
        columns={[
          { key: "id", header: "ID", render: (p) => <Id value={p.id} /> },
          { key: "rfp_id", header: "RFP", render: (p) => <Id value={p.rfp_id} /> },
          { key: "provider", header: "Provider", render: (p) => <Id value={p.provider_id} /> },
          { key: "price", header: "Price", render: (p) => <Koin amount={p.price} /> },
          { key: "description", header: "Description", render: (p) => p.description },
          { key: "status", header: "Status", render: (p) => <Badge value={p.status} /> },
        ]}
        data={proposals}
        empty="No proposals yet"
      />
    </>
  );
}
