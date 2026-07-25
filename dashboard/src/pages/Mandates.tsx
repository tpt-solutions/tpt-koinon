import { useEffect, useState } from "react";
import { api, type Mandate } from "../api.ts";
import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function MandatesPage() {
  const [mandates, setMandates] = useState<Mandate[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api
      .listMandates()
      .then(setMandates)
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Mandates</PageTitle>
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
