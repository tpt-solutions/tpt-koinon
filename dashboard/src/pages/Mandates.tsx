import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

interface MandateRow {
  id: string;
  principal_id: string;
  agent_id: string;
  max_spend: number;
  spent: number;
  status: string;
}

export default function MandatesPage() {
  return (
    <>
      <PageTitle>Mandates</PageTitle>
      <p style={{ color: "#64748b", fontSize: 13, marginBottom: 16 }}>
        Mandate management requires the Go API. Use the CLI to issue mandates:
        <code style={{ marginLeft: 8, color: "#38bdf8" }}>koinon mandate --principal &lt;id&gt; --agent &lt;id&gt; --budget &lt;amount&gt;</code>
      </p>
      <Table
        columns={[
          { key: "id", header: "ID", render: (m: MandateRow) => <Id value={m.id} /> },
          { key: "principal", header: "Principal", render: (m: MandateRow) => <Id value={m.principal_id} /> },
          { key: "agent", header: "Agent", render: (m: MandateRow) => <Id value={m.agent_id} /> },
          { key: "budget", header: "Budget", render: (m: MandateRow) => <Koin amount={m.max_spend} /> },
          { key: "spent", header: "Spent", render: (m: MandateRow) => <Koin amount={m.spent} /> },
          { key: "status", header: "Status", render: (m: MandateRow) => <Badge value={m.status} /> },
        ]}
        data={[]}
        empty="Issue mandates via the CLI"
      />
    </>
  );
}
