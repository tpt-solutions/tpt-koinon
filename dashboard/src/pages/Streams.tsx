import { useEffect, useState } from "react";
import { api, type StreamingPayment } from "../api.ts";
import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function StreamsPage() {
  const [streams, setStreams] = useState<StreamingPayment[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api
      .listStreams()
      .then(setStreams)
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Streaming Payments</PageTitle>
      <Table
        columns={[
          { key: "id", header: "ID", render: (s) => <Id value={s.id} /> },
          { key: "payer", header: "Payer", render: (s) => <Id value={s.payer_id} /> },
          { key: "payee", header: "Payee", render: (s) => <Id value={s.payee_id} /> },
          { key: "rate", header: "Rate/s", render: (s) => <Koin amount={s.rate_per_second} /> },
          { key: "streamed", header: "Streamed", render: (s) => <Koin amount={s.total_streamed} /> },
          { key: "max", header: "Max", render: (s) => <Koin amount={s.max_total} /> },
          { key: "state", header: "State", render: (s) => <Badge value={s.state} /> },
        ]}
        data={streams}
        empty="No streaming payments yet"
      />
    </>
  );
}
