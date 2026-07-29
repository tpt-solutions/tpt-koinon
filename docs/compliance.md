# tpt-koinon Regulatory & Compliance Analysis

## Classification: Pre-paid, Scoped, Revocable Token

The Koin unit, mandate system, and fiat bridge collectively operate as a
**pre-paid access device** under US state money transmitter laws, with specific
structural features that narrow the regulatory perimeter:

### 1. Pre-paid
- All Koin value is backed 1:1 by fiat held at the BaaS provider (conservation
  invariant enforced programmatically).
- No fractional reserves, no lending of user funds, no leverage.
- Users deposit fiat → Koin is minted; Koin is burned → fiat is withdrawn.

### 2. Scoped (Limited Purpose)
- Koin is redeemable only through the tpt-koinon network.
- Mandates restrict spending by agent, category, budget, and time.
- Transfer, escrow, and streaming payment types are enumerated and enforced
  by the ledger's transaction DAG.

### 3. Revocable
- Mandates can be revoked at any time by the issuing principal.
- Revocation cascades to sub-agent delegations.
- Koin balances can be frozen (via mandate revocation + off-ramp freeze).

### Agency-Law Framing
- Agents operate under explicit, written, limited-scope mandates.
- The principal retains full ownership of funds at all times.
- Agents cannot further delegate authority without explicit permission.
- The platform (tpt-koinon) acts as a service provider, not a custodian
  or counterparty.

### Key Regulatory Considerations

| Factor | Status | Notes |
|--------|--------|-------|
| Money transmission | ⚠️ Potentially implicated | Fiat on/off-ramp may require MSB license |
| Custodianship | Avoided | No co-mingling; BaaS provider holds fiat |
| Securities | Not implicated | Koin is a prepaid access device, not an investment |
| AML/KYC | Required | BaaS provider handles identity verification |
| Data privacy (GDPR/CCPA) | Compliant | No PII stored on-ledger; API key auth only |
| Consumer protection | Addressed | Revocable mandates, conservation invariant, audit trail |

### Recommended Next Steps
1. Engage specialized payments counsel for definitive jurisdictional analysis.
2. Implement formal AML/KYC integration with the BaaS provider's identity
   verification APIs.
3. Add terms-of-service and user agreements covering mandate issuance,
   fiat bridge operations, and dispute resolution.
4. Register as a money services business (MSB) in applicable US states
   and file with FinCEN if required.
5. Maintain the conservation invariant as a non-bypassable runtime check
   (currently implemented in koinon-fiat and koinon-settlement).

---

*This document is for internal analysis only and does not constitute legal advice.*
