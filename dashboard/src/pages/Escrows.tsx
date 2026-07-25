import { useEffect, useState } from "react";
import { api, type Escrow } from "../api.ts";
import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function EscrowsPage() {
  const [escrows, setEscrows] = useState<Escrow[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api
      .listEscrows()
      .then(setEscrows)
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Escrows</PageTitle>
      <Table
        columns={[
          { key: "id", header: "ID", render: (e) => <Id value={e.id} /> },
          { key: "buyer", header: "Buyer", render: (e) => <Id value={e.buyer_id} /> },
          { key: "seller", header: "Seller", render: (e) => <Id value={e.seller_id} /> },
          { key: "price", header: "Price", render: (e) => <Koin amount={e.price} /> },
          { key: "fee", header: "Fee", render: (e) => <Koin amount={e.platform_fee} /> },
          { key: "state", header: "State", render: (e) => <Badge value={e.state} /> },
        ]}
        data={escrows}
        empty="No escrows yet"
      />
    </>
  );
}
