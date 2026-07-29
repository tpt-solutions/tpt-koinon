import { useEffect, useState } from "react";
import { api, type SpendAnalyticsResponse } from "../api.ts";
import { PageTitle, Table } from "../components/Table.tsx";

const cardStyle: React.CSSProperties = {
  padding: 20,
  background: "#1e293b",
  borderRadius: 8,
  border: "1px solid #334155",
  marginBottom: 16,
};

function anomalyColor(score: number): string {
  if (score > 2.0) return "#ef4444";
  if (score > 1.0) return "#eab308";
  return "#22c55e";
}

export default function AnalyticsPage() {
  const [data, setData] = useState<SpendAnalyticsResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getSpendAnalytics()
      .then(setData)
      .catch((e) => setError(String(e)));
  }, []);

  if (error) {
    return (
      <>
        <PageTitle>Spend Analytics</PageTitle>
        <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>
      </>
    );
  }

  if (!data) {
    return <p style={{ color: "#64748b" }}>Loading...</p>;
  }

  return (
    <>
      <PageTitle>Spend Analytics</PageTitle>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(180px, 1fr))", gap: 12, marginBottom: 16 }}>
        {[
          { label: "Accounts Analyzed", value: data.summary.total_analyzed },
          { label: "Total Sent", value: data.summary.total_sent_analyzed.toLocaleString() },
          { label: "Total Transactions", value: data.summary.total_transactions },
          { label: "Mean Burn Rate", value: data.summary.mean_burn_rate.toFixed(2) },
          { label: "Anomaly Threshold", value: data.summary.anomaly_threshold },
          { label: "High Anomaly", value: data.summary.high_anomaly_count, color: data.summary.high_anomaly_count > 0 ? "#ef4444" : "#22c55e" },
        ].map((s) => (
          <div key={s.label} style={cardStyle}>
            <div style={{ fontSize: 24, fontWeight: 700, color: (s as any).color || "#38bdf8" }}>{s.value}</div>
            <div style={{ fontSize: 12, color: "#64748b", marginTop: 4 }}>{s.label}</div>
          </div>
        ))}
      </div>

      <div style={cardStyle}>
        <Table
          columns={[
            { key: "account_id", header: "Account ID", render: (a) => <span style={{ fontFamily: "monospace", fontSize: 12 }}>{a.account_id.slice(0, 8)}</span> },
            { key: "total_sent", header: "Total Sent", render: (a) => a.total_sent.toLocaleString() },
            { key: "total_received", header: "Total Received", render: (a) => a.total_received.toLocaleString() },
            { key: "tx_count", header: "Tx Count", render: (a) => a.tx_count },
            { key: "avg_per_tx", header: "Avg/Tx", render: (a) => a.avg_per_tx.toFixed(2) },
            { key: "burn_rate_per_sec", header: "Burn Rate", render: (a) => a.burn_rate_per_sec.toFixed(2) },
            {
              key: "anomaly_score",
              header: "Anomaly Score",
              render: (a) => (
                <span style={{
                  color: anomalyColor(a.anomaly_score),
                  fontWeight: 600,
                }}>
                  {a.anomaly_score.toFixed(2)}
                </span>
              ),
            },
          ]}
          data={data.accounts}
          empty="No accounts to analyze"
        />
      </div>

      <div style={{ ...cardStyle, fontSize: 13, color: "#94a3b8", lineHeight: 1.6 }}>
        <strong style={{ color: "#e2e8f0" }}>About Anomaly Detection</strong>
        <p style={{ marginTop: 8 }}>
          Each account's anomaly score measures how much its average spend per transaction deviates
          from the network mean. A score of 0 means the account behaves exactly like the average.
          Scores above <strong style={{ color: "#eab308" }}>1.0</strong> indicate moderate deviation;
          scores above <strong style={{ color: "#ef4444" }}>2.0</strong> are flagged as high anomaly
          and may warrant further investigation.
        </p>
      </div>
    </>
  );
}
