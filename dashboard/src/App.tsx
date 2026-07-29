import { Routes, Route, NavLink } from "react-router-dom";
import AccountsPage from "./pages/Accounts.tsx";
import MandatesPage from "./pages/Mandates.tsx";
import TransactionsPage from "./pages/Transactions.tsx";
import EscrowsPage from "./pages/Escrows.tsx";
import StreamsPage from "./pages/Streams.tsx";
import RFPsPage from "./pages/RFPs.tsx";
import NegotiationsPage from "./pages/Negotiations.tsx";
import ReputationPage from "./pages/Reputation.tsx";
import KnowledgePage from "./pages/Knowledge.tsx";
import StatsPage from "./pages/Stats.tsx";
import FiatPage from "./pages/Fiat.tsx";
import AnalyticsPage from "./pages/Analytics.tsx";

const links = [
  { to: "/", label: "Stats" },
  { to: "/accounts", label: "Accounts" },
  { to: "/mandates", label: "Mandates" },
  { to: "/transactions", label: "Transactions" },
  { to: "/escrows", label: "Escrows" },
  { to: "/streams", label: "Streams" },
  { to: "/rfps", label: "RFPs" },
  { to: "/negotiations", label: "Negotiations" },
  { to: "/reputation", label: "Reputation" },
  { to: "/fiat", label: "Fiat Bridge" },
  { to: "/analytics", label: "Analytics" },
  { to: "/knowledge", label: "Knowledge" },
];

export default function App() {
  return (
    <div style={{ display: "flex", minHeight: "100vh" }}>
      <nav style={{
        width: 200,
        background: "#1e293b",
        padding: "16px 0",
        borderRight: "1px solid #334155",
      }}>
        <div style={{ padding: "0 16px 16px", fontWeight: 700, fontSize: 16, color: "#38bdf8" }}>
          tpt-koinon
        </div>
        {links.map((l) => (
          <NavLink
            key={l.to}
            to={l.to}
            end={l.to === "/"}
            style={({ isActive }) => ({
              display: "block",
              padding: "8px 16px",
              color: isActive ? "#38bdf8" : "#94a3b8",
              textDecoration: "none",
              fontSize: 14,
              background: isActive ? "#0f172a" : "transparent",
            })}
          >
            {l.label}
          </NavLink>
        ))}
      </nav>
      <main style={{ flex: 1, padding: 24, overflow: "auto" }}>
        <Routes>
          <Route path="/" element={<StatsPage />} />
          <Route path="/accounts" element={<AccountsPage />} />
          <Route path="/mandates" element={<MandatesPage />} />
          <Route path="/transactions" element={<TransactionsPage />} />
          <Route path="/escrows" element={<EscrowsPage />} />
          <Route path="/streams" element={<StreamsPage />} />
          <Route path="/rfps" element={<RFPsPage />} />
          <Route path="/negotiations" element={<NegotiationsPage />} />
          <Route path="/reputation" element={<ReputationPage />} />
          <Route path="/fiat" element={<FiatPage />} />
          <Route path="/analytics" element={<AnalyticsPage />} />
          <Route path="/knowledge" element={<KnowledgePage />} />
        </Routes>
      </main>
    </div>
  );
}
