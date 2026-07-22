import { useEffect, useState } from "react";
import { api, type Transaction } from "../api.ts";
import { PageTitle, Table, Koin, Id } from "../components/Table.tsx";

export default function TransactionsPage() {
  const [txns, setTxns] = useState<Transaction[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    api
      .listTransactions()
      .then(setTxns)
      .catch(() => {})
      .finally(() => setLoading(false));
  }, []);

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;

  return (
    <>
      <PageTitle>Transactions</PageTitle>
      <Table
        columns={[
          { key: "id", header: "ID", render: (t) => <Id value={t.id} /> },
          { key: "kind", header: "Kind", render: (t) => t.kind },
          { key: "from", header: "From", render: (t) => <Id value={t.from_account} /> },
          { key: "to", header: "To", render: (t) => <Id value={t.to_account} /> },
          { key: "amount", header: "Amount", render: (t) => <Koin amount={t.amount} /> },
          { key: "nonce", header: "Nonce", render: (t) => t.nonce },
        ]}
        data={txns}
        empty="No transactions yet"
      />
    </>
  );
}
