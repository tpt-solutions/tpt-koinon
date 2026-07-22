import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function StreamsPage() {
  return (
    <>
      <PageTitle>Streaming Payments</PageTitle>
      <p style={{ color: "#64748b", fontSize: 13, marginBottom: 16 }}>
        Streaming payments require the Go API. Use the CLI:
        <code style={{ marginLeft: 8, color: "#38bdf8" }}>koinon stream --payer &lt;id&gt; --payee &lt;id&gt; --rate &lt;per_sec&gt; --max &lt;total&gt;</code>
      </p>
      <Table
        columns={[
          { key: "id", header: "ID", render: (s: { id: string }) => <Id value={s.id} /> },
          { key: "payer", header: "Payer", render: (s: { payer_id: string }) => <Id value={s.payer_id} /> },
          { key: "payee", header: "Payee", render: (s: { payee_id: string }) => <Id value={s.payee_id} /> },
          { key: "rate", header: "Rate/s", render: (s: { rate_per_second: number }) => <Koin amount={s.rate_per_second} /> },
          { key: "streamed", header: "Streamed", render: (s: { total_streamed: number }) => <Koin amount={s.total_streamed} /> },
          { key: "max", header: "Max", render: (s: { max_total: number }) => <Koin amount={s.max_total} /> },
          { key: "state", header: "State", render: (s: { state: string }) => <Badge value={s.state} /> },
        ]}
        data={[]}
        empty="Create streams via the CLI"
      />
    </>
  );
}
