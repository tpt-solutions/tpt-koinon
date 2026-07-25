import { useEffect, useState } from "react";
import { api, type RFP, type Proposal } from "../api.ts";
import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function RFPsPage() {
  const [rfps, setRfps] = useState<RFP[]>([]);
  const [proposals, setProposals] = useState<Proposal[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    Promise.all([api.listRFPs(), api.listProposals()])
      .then(([r, p]) => { setRfps(r); setProposals(p); })
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>RFPs</PageTitle>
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
