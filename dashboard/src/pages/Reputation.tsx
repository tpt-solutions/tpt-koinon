import { useEffect, useState } from "react";
import { api, type Reputation } from "../api.ts";
import { PageTitle, Table, Id } from "../components/Table.tsx";

const cardStyle: React.CSSProperties = {
  padding: 20,
  background: "#1e293b",
  borderRadius: 8,
  border: "1px solid #334155",
  marginBottom: 16,
};

const inputStyle: React.CSSProperties = {
  padding: "6px 12px",
  background: "#0f172a",
  color: "#e2e8f0",
  border: "1px solid #334155",
  borderRadius: 6,
  fontSize: 13,
};

const labelStyle: React.CSSProperties = {
  fontSize: 12,
  color: "#94a3b8",
  marginBottom: 2,
  display: "block",
};

const btnStyle: React.CSSProperties = {
  padding: "8px 16px",
  color: "#fff",
  border: "none",
  borderRadius: 6,
  cursor: "pointer",
  fontSize: 13,
  fontWeight: 600,
};

function parseError(e: unknown): string {
  if (e instanceof Error) {
    try {
      const body = JSON.parse(e.message);
      if (body.error) return body.error;
    } catch {}
    return e.message;
  }
  return String(e);
}

export default function ReputationPage() {
  const [reputations, setReputations] = useState<Reputation[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [providerId, setProviderId] = useState("");
  const [rating, setRating] = useState("5");
  const [ratingInProgress, setRatingInProgress] = useState(false);

  useEffect(() => {
    load();
  }, []);

  async function load() {
    try {
      const data = await api.listReputations();
      setReputations(data);
    } catch {
      // API may not be running
    } finally {
      setLoading(false);
    }
  }

  async function handleRate() {
    if (!providerId || !rating) return;
    setRatingInProgress(true);
    try {
      const rep = await api.rateProvider(providerId, Number(rating));
      setReputations((prev) => {
        const idx = prev.findIndex((r) => r.provider === rep.provider);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = rep;
          return next;
        }
        return [...prev, rep];
      });
      setProviderId("");
    } catch (e: unknown) {
      setError(parseError(e));
    } finally {
      setRatingInProgress(false);
    }
  }

  if (loading) return <p style={{ color: "#64748b" }}>Loading...</p>;
  if (error) return <p role="alert" style={{ color: "#ef4444" }}>Error: {error}</p>;

  return (
    <>
      <PageTitle>Reputation</PageTitle>

      <div style={{ ...cardStyle, display: "flex", gap: 8, alignItems: "flex-end" }}>
        <div style={{ flex: 1 }}>
          <label htmlFor="rep-provider" style={labelStyle}>Provider ID</label>
          <input id="rep-provider" value={providerId} onChange={(e) => setProviderId(e.target.value)} placeholder="Provider ID" style={{ ...inputStyle, width: "100%" }} aria-required="true" />
        </div>
        <div>
          <label htmlFor="rep-rating" style={labelStyle}>Rating</label>
          <select id="rep-rating" value={rating} onChange={(e) => setRating(e.target.value)} style={inputStyle}>
            <option value="1">1 - Poor</option>
            <option value="2">2 - Below Average</option>
            <option value="3">3 - Average</option>
            <option value="4">4 - Good</option>
            <option value="5">5 - Excellent</option>
          </select>
        </div>
        <button onClick={handleRate} disabled={ratingInProgress} style={{ ...btnStyle, background: "#2563eb", opacity: ratingInProgress ? 0.6 : 1 }}>
          {ratingInProgress ? "Rating..." : "Rate Provider"}
        </button>
      </div>

      <Table
        columns={[
          { key: "provider", header: "Provider", render: (r) => <Id value={r.provider} /> },
          { key: "average", header: "Average Rating", render: (r) => (
            <span style={{ color: "#facc15", fontWeight: 600 }}>
              {"★".repeat(Math.round(r.average))}{"☆".repeat(5 - Math.round(r.average))} ({r.average.toFixed(1)})
            </span>
          )},
          { key: "count", header: "Ratings", render: (r) => r.count },
        ]}
        data={reputations}
        empty="No reputation data yet"
      />
    </>
  );
}
