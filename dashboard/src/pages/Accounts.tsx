import { useEffect, useState } from "react";
import { api, type Account } from "../api.ts";
import { PageTitle, Table, Koin, Id } from "../components/Table.tsx";

export default function AccountsPage() {
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const stats = await api.getStats();
      setAccounts([]);
    } catch (e: unknown) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  async function handleCreate() {
    const account = await api.createAccount();
    setAccounts((prev) => [...prev, account]);
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Accounts</PageTitle>
      <button
        onClick={handleCreate}
        style={{
          marginBottom: 16,
          padding: "6px 16px",
          background: "#2563eb",
          color: "#fff",
          border: "none",
          borderRadius: 6,
          cursor: "pointer",
          fontSize: 13,
        }}
      >
        Create Account
      </button>
      <Table
        columns={[
          { key: "id", header: "ID", render: (a) => <Id value={a.id} /> },
          { key: "balance", header: "Balance", render: (a) => <Koin amount={a.balance} /> },
        ]}
        data={accounts}
        empty="Create an account to get started"
      />
    </>
  );
}
