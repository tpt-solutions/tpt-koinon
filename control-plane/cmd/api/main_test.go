package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"testing"
)

const testAPIKey = "dev-key-12345"

func setupTestServer(t *testing.T) *httptest.Server {
	t.Helper()
	store := NewStore(testAPIKey)

	corsMw := corsMiddleware("*")
	wrap := func(h http.HandlerFunc) http.HandlerFunc {
		return withAPIKey(store, corsMw(withRequestID(h)))
	}

	mux := http.NewServeMux()
	mux.HandleFunc("/health", wrap(handleHealth(nil)))
	mux.HandleFunc("/accounts", wrap(handleAccounts(store)))
	mux.HandleFunc("/accounts/fund", wrap(handleFundAccount(store)))
	mux.HandleFunc("/accounts/balance", wrap(handleGetBalance(store)))
	mux.HandleFunc("/mandates", wrap(handleMandates(store)))
	mux.HandleFunc("/transfers", wrap(handleTransfer(store)))
	mux.HandleFunc("/transactions", wrap(handleListTransactions(store)))
	mux.HandleFunc("/escrows", wrap(handleEscrows(store)))
	mux.HandleFunc("/escrows/release", wrap(handleReleaseEscrow(store)))
	mux.HandleFunc("/escrows/refund", wrap(handleRefundEscrow(store)))
	mux.HandleFunc("/streams", wrap(handleStreams(store)))
	mux.HandleFunc("/streams/checkpoint", wrap(handleCheckpointStream(store)))
	mux.HandleFunc("/rfps", wrap(handleRFPs(store)))
	mux.HandleFunc("/proposals", wrap(handleProposals(store)))
	mux.HandleFunc("/rfps/close", wrap(handleCloseRFP(store)))
	mux.HandleFunc("/proposals/accept", wrap(handleAcceptProposal(store)))
	mux.HandleFunc("/proposals/reject", wrap(handleRejectProposal(store)))
	mux.HandleFunc("/negotiations", wrap(handleNegotiations(store)))
	mux.HandleFunc("/negotiations/conclude", wrap(handleConcludeNegotiation(store)))
	mux.HandleFunc("/reputation", wrap(handleGetReputation(store)))
	mux.HandleFunc("/reputation/rate", wrap(handleRateProvider(store)))
	mux.HandleFunc("/facts", wrap(handleQueryFacts(store)))
	mux.HandleFunc("/facts/assert", wrap(handleAssertFact(store)))
	mux.HandleFunc("/fiat/on-ramp", wrap(handleFiatOnRamp(store)))
	mux.HandleFunc("/fiat/off-ramp", wrap(handleFiatOffRamp(store)))
	mux.HandleFunc("/fiat/transactions", wrap(handleListFiatTransactions(store)))
	mux.HandleFunc("/stats", wrap(handleStats(store)))

	return httptest.NewServer(mux)
}

func doReq(t *testing.T, server *httptest.Server, method, path string, body interface{}) *http.Response {
	t.Helper()
	var reqBody *bytes.Buffer
	if body != nil {
		b, err := json.Marshal(body)
		if err != nil {
			t.Fatalf("marshal body: %v", err)
		}
		reqBody = bytes.NewBuffer(b)
	} else {
		reqBody = bytes.NewBuffer(nil)
	}
	req, err := http.NewRequest(method, server.URL+path, reqBody)
	if err != nil {
		t.Fatalf("create request: %v", err)
	}
	req.Header.Set("X-API-Key", testAPIKey)
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("do request: %v", err)
	}
	return resp
}

func decodeJSON(t *testing.T, resp *http.Response, v interface{}) {
	t.Helper()
	defer resp.Body.Close()
	if err := json.NewDecoder(resp.Body).Decode(v); err != nil {
		t.Fatalf("decode response: %v", err)
	}
}

func createAccount(t *testing.T, server *httptest.Server) string {
	t.Helper()
	resp := doReq(t, server, http.MethodPost, "/accounts", nil)
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("create account: status %d", resp.StatusCode)
	}
	var acct Account
	decodeJSON(t, resp, &acct)
	return acct.ID
}

func fundAccount(t *testing.T, server *httptest.Server, accountID string, amount int64) {
	t.Helper()
	resp := doReq(t, server, http.MethodPost, "/accounts/fund", map[string]interface{}{
		"account_id": accountID,
		"amount":     amount,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("fund account: status %d", resp.StatusCode)
	}
}

// ── Auth Tests ────────────────────────────────────────────────────

func TestAuth_MissingKey(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	req, _ := http.NewRequest(http.MethodGet, server.URL+"/accounts", nil)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("request: %v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusUnauthorized {
		t.Errorf("expected 401, got %d", resp.StatusCode)
	}
}

func TestAuth_InvalidKey(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	req, _ := http.NewRequest(http.MethodGet, server.URL+"/accounts", nil)
	req.Header.Set("X-API-Key", "wrong-key")
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("request: %v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusUnauthorized {
		t.Errorf("expected 401, got %d", resp.StatusCode)
	}
}

func TestAuth_ValidKey(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	resp := doReq(t, server, http.MethodGet, "/accounts", nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("expected 200, got %d", resp.StatusCode)
	}
}

func TestAuth_HealthNoAuth(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	req, _ := http.NewRequest(http.MethodGet, server.URL+"/health", nil)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatalf("request: %v", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("expected 200, got %d", resp.StatusCode)
	}
}

// ── Account Tests ─────────────────────────────────────────────────

func TestCreateAccount(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	resp := doReq(t, server, http.MethodPost, "/accounts", nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusCreated {
		t.Errorf("expected 201, got %d", resp.StatusCode)
	}
	var acct Account
	decodeJSON(t, resp, &acct)
	if acct.ID == "" {
		t.Error("expected account ID to be set")
	}
}

func TestListAccounts(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	createAccount(t, server)
	createAccount(t, server)

	resp := doReq(t, server, http.MethodGet, "/accounts", nil)
	defer resp.Body.Close()
	var page struct {
		Data   []Account `json:"data"`
		Total  int       `json:"total"`
		Limit  int       `json:"limit"`
		Offset int       `json:"offset"`
	}
	decodeJSON(t, resp, &page)
	if len(page.Data) != 2 {
		t.Errorf("expected 2 accounts, got %d", len(page.Data))
	}
	if page.Total != 2 {
		t.Errorf("expected total 2, got %d", page.Total)
	}
}

func TestFundAccount(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	id := createAccount(t, server)
	resp := doReq(t, server, http.MethodPost, "/accounts/fund", map[string]interface{}{
		"account_id": id,
		"amount":     1000000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("expected 200, got %d", resp.StatusCode)
	}
}

func TestFundAccount_NegativeAmount(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	id := createAccount(t, server)
	resp := doReq(t, server, http.MethodPost, "/accounts/fund", map[string]interface{}{
		"account_id": id,
		"amount":     -100,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400 for negative amount, got %d", resp.StatusCode)
	}
}

func TestGetBalance(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	id := createAccount(t, server)
	fundAccount(t, server, id, 5000000)

	resp := doReq(t, server, http.MethodGet, "/accounts/balance?account_id="+id, nil)
	defer resp.Body.Close()
	var acct Account
	decodeJSON(t, resp, &acct)
	if acct.Balance != 5000000 {
		t.Errorf("expected balance 5000000, got %d", acct.Balance)
	}
}

// ── Transfer Tests ────────────────────────────────────────────────

func TestTransfer_Success(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	alice := createAccount(t, server)
	bob := createAccount(t, server)
	fundAccount(t, server, alice, 10000000)

	resp := doReq(t, server, http.MethodPost, "/transfers", map[string]interface{}{
		"from_account": alice,
		"to_account":   bob,
		"amount":       3000000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("expected 200, got %d", resp.StatusCode)
	}
}

func TestTransfer_InsufficientBalance(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	alice := createAccount(t, server)
	bob := createAccount(t, server)
	fundAccount(t, server, alice, 1000)

	resp := doReq(t, server, http.MethodPost, "/transfers", map[string]interface{}{
		"from_account": alice,
		"to_account":   bob,
		"amount":       5000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400, got %d", resp.StatusCode)
	}
}

func TestTransfer_NegativeAmount(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	alice := createAccount(t, server)
	bob := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/transfers", map[string]interface{}{
		"from_account": alice,
		"to_account":   bob,
		"amount":       -100,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400, got %d", resp.StatusCode)
	}
}

// ── Mandate Tests ─────────────────────────────────────────────────

func TestIssueMandate(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	principal := createAccount(t, server)
	agent := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/mandates", map[string]interface{}{
		"principal_id": principal,
		"agent_id":     agent,
		"max_spend":    5000000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusCreated {
		t.Errorf("expected 201, got %d", resp.StatusCode)
	}
	var mandate Mandate
	decodeJSON(t, resp, &mandate)
	if mandate.Status != "active" {
		t.Errorf("expected status 'active', got %q", mandate.Status)
	}
}

func TestListMandates(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	principal := createAccount(t, server)
	agent := createAccount(t, server)

	doReq(t, server, http.MethodPost, "/mandates", map[string]interface{}{
		"principal_id": principal,
		"agent_id":     agent,
		"max_spend":    1000000,
	})

	resp := doReq(t, server, http.MethodGet, "/mandates", nil)
	defer resp.Body.Close()
	var page struct {
		Data   []Mandate `json:"data"`
		Total  int       `json:"total"`
		Limit  int       `json:"limit"`
		Offset int       `json:"offset"`
	}
	decodeJSON(t, resp, &page)
	if len(page.Data) != 1 {
		t.Errorf("expected 1 mandate, got %d", len(page.Data))
	}
}

// ── Escrow Tests ──────────────────────────────────────────────────

func TestEscrowLifecycle(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	buyer := createAccount(t, server)
	seller := createAccount(t, server)
	fundAccount(t, server, buyer, 10000000)

	resp := doReq(t, server, http.MethodPost, "/escrows", map[string]interface{}{
		"buyer_id":     buyer,
		"seller_id":    seller,
		"price":        5000000,
		"platform_fee": 250000,
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("create escrow: status %d", resp.StatusCode)
	}
	var escrow Escrow
	decodeJSON(t, resp, &escrow)
	if escrow.State != "Pending" {
		t.Errorf("expected state Pending, got %q", escrow.State)
	}

	resp = doReq(t, server, http.MethodPost, "/escrows/release?escrow_id="+escrow.ID, nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("release escrow: status %d", resp.StatusCode)
	}
}

func TestEscrow_Refund(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	buyer := createAccount(t, server)
	seller := createAccount(t, server)
	fundAccount(t, server, buyer, 10000000)

	resp := doReq(t, server, http.MethodPost, "/escrows", map[string]interface{}{
		"buyer_id":     buyer,
		"seller_id":    seller,
		"price":        3000000,
		"platform_fee": 100000,
	})
	var escrow Escrow
	decodeJSON(t, resp, &escrow)

	resp = doReq(t, server, http.MethodPost, "/escrows/refund?escrow_id="+escrow.ID, nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("refund escrow: status %d", resp.StatusCode)
	}
}

func TestEscrow_NegativePrice(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	buyer := createAccount(t, server)
	seller := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/escrows", map[string]interface{}{
		"buyer_id":     buyer,
		"seller_id":    seller,
		"price":        -1000,
		"platform_fee": 0,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400, got %d", resp.StatusCode)
	}
}

// ── Stream Tests ──────────────────────────────────────────────────

func TestStreamLifecycle(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	payer := createAccount(t, server)
	payee := createAccount(t, server)
	fundAccount(t, server, payer, 10000000)

	resp := doReq(t, server, http.MethodPost, "/streams", map[string]interface{}{
		"payer_id":        payer,
		"payee_id":        payee,
		"rate_per_second": 100000,
		"max_total":       5000000,
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("create stream: status %d", resp.StatusCode)
	}
	var stream StreamingPayment
	decodeJSON(t, resp, &stream)
	if stream.State != "Active" {
		t.Errorf("expected state Active, got %q", stream.State)
	}

	resp = doReq(t, server, http.MethodPost, "/streams/checkpoint?stream_id="+stream.ID, nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("checkpoint stream: status %d", resp.StatusCode)
	}
}

func TestStream_NegativeRate(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	payer := createAccount(t, server)
	payee := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/streams", map[string]interface{}{
		"payer_id":        payer,
		"payee_id":        payee,
		"rate_per_second": -100,
		"max_total":       1000000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400, got %d", resp.StatusCode)
	}
}

// ── RFP & Proposal Tests ─────────────────────────────────────────

func TestRFPAndProposal(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	requester := createAccount(t, server)
	provider := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/rfps", map[string]interface{}{
		"requester_id": requester,
		"description":  "Need GPU compute",
		"category":     "compute",
		"max_budget":   10000000,
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("create RFP: status %d", resp.StatusCode)
	}
	var rfp RFP
	decodeJSON(t, resp, &rfp)

	resp = doReq(t, server, http.MethodPost, "/proposals", map[string]interface{}{
		"rfp_id":      rfp.ID,
		"provider_id": provider,
		"price":       8000000,
		"description": "8x A100 GPU cluster",
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("submit proposal: status %d", resp.StatusCode)
	}
	var proposal Proposal
	decodeJSON(t, resp, &proposal)

	resp = doReq(t, server, http.MethodPost, "/rfps/close?rfp_id="+rfp.ID, nil)
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("close RFP: status %d", resp.StatusCode)
	}

	resp = doReq(t, server, http.MethodPost, "/proposals/accept", map[string]interface{}{
		"proposal_id": proposal.ID,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("accept proposal: status %d", resp.StatusCode)
	}
}

func TestRejectProposal(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	requester := createAccount(t, server)
	provider := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/rfps", map[string]interface{}{
		"requester_id": requester,
		"description":  "Need data processing",
		"category":     "data",
		"max_budget":   5000000,
	})
	var rfp RFP
	decodeJSON(t, resp, &rfp)

	resp = doReq(t, server, http.MethodPost, "/proposals", map[string]interface{}{
		"rfp_id":      rfp.ID,
		"provider_id": provider,
		"price":       4000000,
		"description": "ETL pipeline",
	})
	var proposal Proposal
	decodeJSON(t, resp, &proposal)

	resp = doReq(t, server, http.MethodPost, "/proposals/reject", map[string]interface{}{
		"proposal_id": proposal.ID,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("reject proposal: status %d", resp.StatusCode)
	}
}

// ── Negotiation Tests ────────────────────────────────────────────

func TestNegotiationLifecycle(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	buyer := createAccount(t, server)
	seller := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/negotiations", map[string]interface{}{
		"buyer_id":  buyer,
		"seller_id": seller,
		"service":   "LLM inference",
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("create negotiation: status %d", resp.StatusCode)
	}
	var neg Negotiation
	decodeJSON(t, resp, &neg)

	resp = doReq(t, server, http.MethodPost, "/negotiations/conclude", map[string]interface{}{
		"negotiation_id": neg.ID,
		"outcome":        "agreed",
		"agreed_price":   5000000,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("conclude negotiation: status %d", resp.StatusCode)
	}
}

// ── Reputation Tests ──────────────────────────────────────────────

func TestRateAndReputation(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	provider := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/reputation/rate", map[string]interface{}{
		"provider_id": provider,
		"rating":      5,
	})
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("rate provider: status %d", resp.StatusCode)
	}

	resp = doReq(t, server, http.MethodGet, "/reputation?provider_id="+provider, nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("get reputation: status %d", resp.StatusCode)
	}
}

func TestRate_InvalidRating(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	provider := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/reputation/rate", map[string]interface{}{
		"provider_id": provider,
		"rating":      10,
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusBadRequest {
		t.Errorf("expected 400 for rating 10, got %d", resp.StatusCode)
	}
}

// ── Knowledge Tests ───────────────────────────────────────────────

func TestAssertAndQueryFacts(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	resp := doReq(t, server, http.MethodPost, "/facts/assert", map[string]interface{}{
		"subject":    "agent-1",
		"predicate":  "has_capability",
		"object":     "llm_inference",
		"confidence": 0.9,
	})
	if resp.StatusCode != http.StatusCreated {
		t.Fatalf("assert fact: status %d", resp.StatusCode)
	}

	resp = doReq(t, server, http.MethodGet, "/facts?subject=agent-1", nil)
	defer resp.Body.Close()
	var factsPage struct {
		Data   []AgentFact `json:"data"`
		Total  int         `json:"total"`
		Limit  int         `json:"limit"`
		Offset int         `json:"offset"`
	}
	decodeJSON(t, resp, &factsPage)
	if len(factsPage.Data) != 1 {
		t.Errorf("expected 1 fact, got %d", len(factsPage.Data))
	}
}

func TestAssertFact_DefaultConfidence(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	resp := doReq(t, server, http.MethodPost, "/facts/assert", map[string]interface{}{
		"subject":   "agent-1",
		"predicate": "status",
		"object":    "available",
	})
	var fact AgentFact
	decodeJSON(t, resp, &fact)
	if fact.Confidence != 1.0 {
		t.Errorf("expected default confidence 1.0, got %f", fact.Confidence)
	}
}

// ── Fiat Bridge Tests ────────────────────────────────────────────

func TestFiatOnRamp(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	account := createAccount(t, server)

	resp := doReq(t, server, http.MethodPost, "/fiat/on-ramp", map[string]interface{}{
		"account_id": account,
		"amount":     5000000,
		"reference":  "stripe-deposit-123",
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("fiat on-ramp: status %d", resp.StatusCode)
	}
}

func TestFiatOffRamp(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	account := createAccount(t, server)
	fundAccount(t, server, account, 10000000)

	resp := doReq(t, server, http.MethodPost, "/fiat/off-ramp", map[string]interface{}{
		"account_id": account,
		"amount":     3000000,
		"reference":  "stripe-withdrawal-456",
	})
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("fiat off-ramp: status %d", resp.StatusCode)
	}
}

// ── Stats Test ────────────────────────────────────────────────────

func TestStats(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	resp := doReq(t, server, http.MethodGet, "/stats", nil)
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		t.Errorf("expected 200, got %d", resp.StatusCode)
	}
	var stats map[string]interface{}
	decodeJSON(t, resp, &stats)
	if _, ok := stats["accounts"]; !ok {
		t.Error("expected 'accounts' in stats")
	}
}

// ── Transactions Test ────────────────────────────────────────────

func TestListTransactions(t *testing.T) {
	server := setupTestServer(t)
	defer server.Close()

	alice := createAccount(t, server)
	bob := createAccount(t, server)
	fundAccount(t, server, alice, 1000000)

	doReq(t, server, http.MethodPost, "/transfers", map[string]interface{}{
		"from_account": alice,
		"to_account":   bob,
		"amount":       500000,
	})

	resp := doReq(t, server, http.MethodGet, "/transactions", nil)
	defer resp.Body.Close()
	var page struct {
		Data   []Transaction `json:"data"`
		Total  int           `json:"total"`
		Limit  int           `json:"limit"`
		Offset int           `json:"offset"`
	}
	decodeJSON(t, resp, &page)
	if len(page.Data) < 2 {
		t.Errorf("expected at least 2 transactions (fund + transfer), got %d", len(page.Data))
	}
}
