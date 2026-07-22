import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function RFPsPage() {
  return (
    <>
      <PageTitle>RFPs & Proposals</PageTitle>
      <p style={{ color: "#64748b", fontSize: 13, marginBottom: 16 }}>
        RFPs and proposals require the Go API. Use the CLI:
        <code style={{ marginLeft: 8, color: "#38bdf8" }}>koinon rfp --requester &lt;id&gt; --description &lt;text&gt; --category &lt;cat&gt; --budget &lt;amount&gt;</code>
      </p>
      <Table
        columns={[
          { key: "id", header: "ID", render: (r: { id: string }) => <Id value={r.id} /> },
          { key: "requester", header: "Requester", render: (r: { requester_id: string }) => <Id value={r.requester_id} /> },
          { key: "category", header: "Category", render: (r: { category: string }) => r.category },
          { key: "budget", header: "Budget", render: (r: { max_budget: number }) => <Koin amount={r.max_budget} /> },
          { key: "status", header: "Status", render: (r: { status: string }) => <Badge value={r.status} /> },
        ]}
        data={[]}
        empty="Create RFPs via the CLI"
      />
    </>
  );
}
