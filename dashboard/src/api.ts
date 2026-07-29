import { KoinonClient } from "@tpt-solutions/koinon-sdk";

export type {
  KoinAmount,
  Account,
  Mandate,
  Transaction,
  Escrow,
  StreamingPayment,
  RFP,
  Proposal,
  Negotiation,
  AgentFact,
  Reputation,
  Stats,
  FiatTransaction,
  AccountSpend,
  SpendAnalyticsResponse,
} from "@tpt-solutions/koinon-sdk";

const API_KEY = (import.meta as any).env?.VITE_API_KEY || "dev-key-12345";
const API_BASE = (import.meta as any).env?.VITE_API_BASE || "http://localhost:8080";

export const api = new KoinonClient(API_BASE, API_KEY);
