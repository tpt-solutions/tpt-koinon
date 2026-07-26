interface Column<T> {
  key: string;
  header: string;
  render: (row: T) => React.ReactNode;
}

interface TableProps<T> {
  columns: Column<T>[];
  data: T[];
  empty?: string;
}

export function Table<T>({ columns, data, empty = "No data" }: TableProps<T>) {
  if (data.length === 0) {
    return <p style={{ color: "#64748b", fontSize: 14 }}>{empty}</p>;
  }

  return (
    <table style={{ width: "100%", borderCollapse: "collapse", fontSize: 13 }}>
      <thead>
        <tr>
          {columns.map((c) => (
            <th
              key={c.key}
              style={{
                textAlign: "left",
                padding: "8px 12px",
                borderBottom: "2px solid #334155",
                color: "#94a3b8",
                fontWeight: 600,
              }}
            >
              {c.header}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {data.map((row, i) => (
          <tr key={i} style={{ borderBottom: "1px solid #1e293b" }}>
            {columns.map((c) => (
              <td key={c.key} style={{ padding: "6px 12px", color: "#e2e8f0" }}>
                {c.render(row)}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export function Badge({ value }: { value: string }) {
  const colors: Record<string, string> = {
    active: "#22c55e",
    suspended: "#eab308",
    revoked: "#ef4444",
    expired: "#64748b",
    Pending: "#eab308",
    Released: "#22c55e",
    Refunded: "#ef4444",
    Open: "#38bdf8",
    Closed: "#64748b",
    Awarded: "#22c55e",
    Submitted: "#38bdf8",
    Accepted: "#22c55e",
    Rejected: "#ef4444",
    Withdrawn: "#64748b",
    Agreed: "#22c55e",
    TimedOut: "#eab308",
    Aborted: "#ef4444",
    Active: "#22c55e",
    Paused: "#eab308",
    Terminated: "#64748b",
  };
  const color = colors[value] ?? "#94a3b8";
  return (
    <span style={{
      display: "inline-block",
      padding: "2px 8px",
      borderRadius: 4,
      fontSize: 11,
      fontWeight: 600,
      color,
      background: `${color}22`,
    }}>
      {value}
    </span>
  );
}

export function PageTitle({ children }: { children: React.ReactNode }) {
  return (
    <h1 style={{ fontSize: 20, fontWeight: 700, marginBottom: 16, color: "#f1f5f9" }}>
      {children}
    </h1>
  );
}

export function Koin({ amount }: { amount: number }) {
  return <span style={{ fontVariantNumeric: "tabular-nums" }}>{amount.toLocaleString()} K</span>;
}

export function Id({ value }: { value: string }) {
  return <span style={{ fontFamily: "monospace", fontSize: 12, color: "#64748b" }}>{value.slice(0, 8)}</span>;
}
