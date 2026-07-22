import { PageTitle, Table, Koin, Id, Badge } from "../components/Table.tsx";

export default function EscrowsPage() {
  return (
    <>
      <PageTitle>Escrows</PageTitle>
      <p style={{ color: "#64748b", fontSize: 13, marginBottom: 16 }}>
        Escrow management requires the Go API. Use the CLI to create escrows:
        <code style={{ marginLeft: 8, color: "#38bdf8" }}>koinon escrow --buyer &lt;id&gt; --seller &lt;id&gt; --price &lt;amount&gt;</code>
      </p>
      <Table
        columns={[
          { key: "id", header: "ID", render: (e: { id: string }) => <Id value={e.id} /> },
          { key: "buyer", header: "Buyer", render: (e: { buyer_id: string }) => <Id value={e.buyer_id} /> },
          { key: "seller", header: "Seller", render: (e: { seller_id: string }) => <Id value={e.seller_id} /> },
          { key: "price", header: "Price", render: (e: { price: number }) => <Koin amount={e.price} /> },
          { key: "fee", header: "Fee", render: (e: { platform_fee: number }) => <Koin amount={e.platform_fee} /> },
          { key: "state", header: "State", render: (e: { state: string }) => <Badge value={e.state} /> },
        ]}
        data={[]}
        empty="Create escrows via the CLI"
      />
    </>
  );
}
