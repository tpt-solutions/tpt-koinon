package main

import (
	"encoding/json"
	"log"
	"math"
	"net/http"
	"time"

	"github.com/google/uuid"
)

type Account struct {
	ID      string  `json:"id"`
	Balance float64 `json:"balance"`
}

type Mandate struct {
	ID        string  `json:"id"`
	Principal string  `json:"principal_id"`
	Agent     string  `json:"agent_id"`
	MaxSpend  float64 `json:"max_spend"`
	Spent     float64 `json:"spent"`
	Status    string  `json:"status"`
}

type Transaction struct {
	ID     string  `json:"id"`
	Kind   string  `json:"kind"`
	From   string  `json:"from_account"`
	To     string  `json:"to_account"`
	Amount float64 `json:"amount"`
	Nonce  uint64  `json:"nonce"`
}

type Escrow struct {
	ID       string  `json:"id"`
	Buyer    string  `json:"buyer_id"`
	Seller   string  `json:"seller_id"`
	Platform string  `json:"platform_id"`
	Price    float64 `json:"price"`
	Fee      float64 `json:"platform_fee"`
	State    string  `json:"state"`
}

type StreamingPayment struct {
	ID            string  `json:"id"`
	Payer         string  `json:"payer_id"`
	Payee         string  `json:"payee_id"`
	RatePerSecond float64 `json:"rate_per_second"`
	MaxTotal      float64 `json:"max_total"`
	TotalStreamed float64 `json:"total_streamed"`
	State         string  `json:"state"`
}

type RFP struct {
	ID          string    `json:"id"`
	Requester   string    `json:"requester_id"`
	Description string    `json:"description"`
	Category    string    `json:"category"`
	MaxBudget   float64   `json:"max_budget"`
	Status      string    `json:"status"`
	Deadline    time.Time `json:"deadline"`
}

type Proposal struct {
	ID         string  `json:"id"`
	RFPID      string  `json:"rfp_id"`
	Provider   string  `json:"provider_id"`
	Price      float64 `json:"price"`
	Desc       string  `json:"description"`
	Status     string  `json:"status"`
}

type Negotiation struct {
	ID          string  `json:"id"`
	Buyer       string  `json:"buyer_id"`
	Seller      string  `json:"seller_id"`
	Service     string  `json:"service"`
	Outcome     string  `json:"outcome,omitempty"`
	AgreedPrice float64 `json:"agreed_price,omitempty"`
}

type AgentFact struct {
	Subject   string  `json:"subject"`
	Predicate string  `json:"predicate"`
	Object    string  `json:"object"`
	Confidence float32 `json:"confidence"`
}

var (
	accounts      = make(map[string]*Account)
	mandates      = make(map[string]*Mandate)
	transactions  = make([]Transaction, 0)
	escrows       = make(map[string]*Escrow)
	streams       = make(map[string]*StreamingPayment)
	rfps          = make(map[string]*RFP)
	proposals     = make(map[string]*Proposal)
	negotiations  = make(map[string]*Negotiation)
	agentFacts    = make([]AgentFact, 0)
	ratings       = make(map[string][]int)
)

func corsMiddleware(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Access-Control-Allow-Origin", "*")
		w.Header().Set("Access-Control-Allow-Methods", "GET, POST, PUT, OPTIONS")
		w.Header().Set("Access-Control-Allow-Headers", "Content-Type")
		if r.Method == http.MethodOptions {
			w.WriteHeader(http.StatusNoContent)
			return
		}
		next(w, r)
	}
}

func jsonResponse(w http.ResponseWriter, status int, v interface{}) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(v)
}

func handleCreateAccount(w http.ResponseWriter, r *http.Request) {
	id := uuid.New().String()
	accounts[id] = &Account{ID: id, Balance: 0}
	jsonResponse(w, http.StatusCreated, accounts[id])
}

func handleFundAccount(w http.ResponseWriter, r *http.Request) {
	var req struct {
		AccountID string  `json:"account_id"`
		Amount    float64 `json:"amount"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	acct, ok := accounts[req.AccountID]
	if !ok {
		http.Error(w, "account not found", http.StatusNotFound)
		return
	}
	acct.Balance += req.Amount
	tx := Transaction{
		ID:     uuid.New().String(),
		Kind:   "Deposit",
		From:   "00000000-0000-0000-0000-000000000000",
		To:     req.AccountID,
		Amount: req.Amount,
		Nonce:  uint64(len(transactions) + 1),
	}
	transactions = append(transactions, tx)
	jsonResponse(w, http.StatusOK, acct)
}

func handleIssueMandate(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Principal string  `json:"principal_id"`
		Agent     string  `json:"agent_id"`
		MaxSpend  float64 `json:"max_spend"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	if _, ok := accounts[req.Principal]; !ok {
		http.Error(w, "principal account not found", http.StatusNotFound)
		return
	}
	id := uuid.New().String()
	mandate := &Mandate{
		ID:        id,
		Principal: req.Principal,
		Agent:     req.Agent,
		MaxSpend:  req.MaxSpend,
		Spent:     0,
		Status:    "active",
	}
	mandates[id] = mandate
	jsonResponse(w, http.StatusCreated, mandate)
}

func handleTransfer(w http.ResponseWriter, r *http.Request) {
	var req struct {
		From   string  `json:"from_account"`
		To     string  `json:"to_account"`
		Amount float64 `json:"amount"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	fromAcct, ok := accounts[req.From]
	if !ok {
		http.Error(w, "source account not found", http.StatusNotFound)
		return
	}
	toAcct, ok := accounts[req.To]
	if !ok {
		http.Error(w, "destination account not found", http.StatusNotFound)
		return
	}
	if fromAcct.Balance < req.Amount {
		http.Error(w, "insufficient balance", http.StatusBadRequest)
		return
	}
	fromAcct.Balance -= req.Amount
	toAcct.Balance += req.Amount
	tx := Transaction{
		ID:     uuid.New().String(),
		Kind:   "Transfer",
		From:   req.From,
		To:     req.To,
		Amount: req.Amount,
		Nonce:  uint64(len(transactions) + 1),
	}
	transactions = append(transactions, tx)
	jsonResponse(w, http.StatusOK, map[string]string{"transaction_id": tx.ID})
}

func handleGetBalance(w http.ResponseWriter, r *http.Request) {
	accountID := r.URL.Query().Get("account_id")
	acct, ok := accounts[accountID]
	if !ok {
		http.Error(w, "account not found", http.StatusNotFound)
		return
	}
	jsonResponse(w, http.StatusOK, acct)
}

func handleListTransactions(w http.ResponseWriter, r *http.Request) {
	jsonResponse(w, http.StatusOK, transactions)
}

// ── Escrow Endpoints ─────────────────────────────────────────────

func handleCreateEscrow(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Buyer  string  `json:"buyer_id"`
		Seller string  `json:"seller_id"`
		Price  float64 `json:"price"`
		Fee    float64 `json:"platform_fee"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	if req.Fee > req.Price {
		http.Error(w, "fee exceeds price", http.StatusBadRequest)
		return
	}
	platform := uuid.New().String()
	accounts[platform] = &Account{ID: platform, Balance: 0}
	escrow := &Escrow{
		ID:       uuid.New().String(),
		Buyer:    req.Buyer,
		Seller:   req.Seller,
		Platform: platform,
		Price:    req.Price,
		Fee:      req.Fee,
		State:    "Pending",
	}
	escrows[escrow.ID] = escrow
	jsonResponse(w, http.StatusCreated, escrow)
}

func handleReleaseEscrow(w http.ResponseWriter, r *http.Request) {
	escrowID := r.URL.Query().Get("escrow_id")
	esc, ok := escrows[escrowID]
	if !ok {
		http.Error(w, "escrow not found", http.StatusNotFound)
		return
	}
	if esc.State != "Pending" {
		http.Error(w, "escrow is not pending", http.StatusBadRequest)
		return
	}
	esc.State = "Released"
	sellerProceeds := esc.Price - esc.Fee
	if buyer, ok := accounts[esc.Buyer]; ok {
		buyer.Balance -= esc.Price
	}
	if seller, ok := accounts[esc.Seller]; ok {
		seller.Balance += sellerProceeds
	}
	if plat, ok := accounts[esc.Platform]; ok {
		plat.Balance += esc.Fee
	}
	jsonResponse(w, http.StatusOK, esc)
}

func handleRefundEscrow(w http.ResponseWriter, r *http.Request) {
	escrowID := r.URL.Query().Get("escrow_id")
	esc, ok := escrows[escrowID]
	if !ok {
		http.Error(w, "escrow not found", http.StatusNotFound)
		return
	}
	if esc.State != "Pending" {
		http.Error(w, "escrow is not pending", http.StatusBadRequest)
		return
	}
	esc.State = "Refunded"
	jsonResponse(w, http.StatusOK, esc)
}

// ── Streaming Payment Endpoints ──────────────────────────────────

func handleCreateStream(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Payer         string  `json:"payer_id"`
		Payee         string  `json:"payee_id"`
		RatePerSecond float64 `json:"rate_per_second"`
		MaxTotal      float64 `json:"max_total"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	if req.RatePerSecond <= 0 {
		http.Error(w, "rate must be positive", http.StatusBadRequest)
		return
	}
	stream := &StreamingPayment{
		ID:            uuid.New().String(),
		Payer:         req.Payer,
		Payee:         req.Payee,
		RatePerSecond: req.RatePerSecond,
		MaxTotal:      req.MaxTotal,
		TotalStreamed: 0,
		State:         "Active",
	}
	streams[stream.ID] = stream
	jsonResponse(w, http.StatusCreated, stream)
}

func handleCheckpointStream(w http.ResponseWriter, r *http.Request) {
	streamID := r.URL.Query().Get("stream_id")
	stream, ok := streams[streamID]
	if !ok {
		http.Error(w, "stream not found", http.StatusNotFound)
		return
	}
	if stream.State != "Active" {
		http.Error(w, "stream is not active", http.StatusBadRequest)
		return
	}
	elapsed := time.Since(time.Now()).Seconds()
	if elapsed < 0 {
		elapsed = 1
	}
	amount := stream.RatePerSecond * math.Min(elapsed, 1)
	remaining := stream.MaxTotal - stream.TotalStreamed
	if amount > remaining {
		amount = remaining
	}
	stream.TotalStreamed += amount
	if stream.TotalStreamed >= stream.MaxTotal {
		stream.State = "Terminated"
	}
	jsonResponse(w, http.StatusOK, stream)
}

// ── RFP & Proposal Endpoints ─────────────────────────────────────

func handleCreateRFP(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Requester   string  `json:"requester_id"`
		Description string  `json:"description"`
		Category    string  `json:"category"`
		MaxBudget   float64 `json:"max_budget"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	rfp := &RFP{
		ID:          uuid.New().String(),
		Requester:   req.Requester,
		Description: req.Description,
		Category:    req.Category,
		MaxBudget:   req.MaxBudget,
		Status:      "Open",
		Deadline:    time.Now().Add(24 * time.Hour),
	}
	rfps[rfp.ID] = rfp
	jsonResponse(w, http.StatusCreated, rfp)
}

func handleSubmitProposal(w http.ResponseWriter, r *http.Request) {
	var req struct {
		RFPID      string  `json:"rfp_id"`
		Provider   string  `json:"provider_id"`
		Price      float64 `json:"price"`
		Desc       string  `json:"description"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	rfp, ok := rfps[req.RFPID]
	if !ok {
		http.Error(w, "RFP not found", http.StatusNotFound)
		return
	}
	if rfp.Status != "Open" {
		http.Error(w, "RFP is not open", http.StatusBadRequest)
		return
	}
	proposal := &Proposal{
		ID:       uuid.New().String(),
		RFPID:    req.RFPID,
		Provider: req.Provider,
		Price:    req.Price,
		Desc:     req.Desc,
		Status:   "Submitted",
	}
	proposals[proposal.ID] = proposal
	jsonResponse(w, http.StatusCreated, proposal)
}

func handleCloseRFP(w http.ResponseWriter, r *http.Request) {
	rfpID := r.URL.Query().Get("rfp_id")
	rfp, ok := rfps[rfpID]
	if !ok {
		http.Error(w, "RFP not found", http.StatusNotFound)
		return
	}
	rfp.Status = "Closed"
	jsonResponse(w, http.StatusOK, rfp)
}

// ── Negotiation Endpoint ─────────────────────────────────────────

func handleCreateNegotiation(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Buyer   string `json:"buyer_id"`
		Seller  string `json:"seller_id"`
		Service string `json:"service"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	neg := &Negotiation{
		ID:      uuid.New().String(),
		Buyer:   req.Buyer,
		Seller:  req.Seller,
		Service: req.Service,
	}
	negotiations[neg.ID] = neg
	jsonResponse(w, http.StatusCreated, neg)
}

// ── Reputation Endpoint ──────────────────────────────────────────

func handleRateProvider(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Provider string `json:"provider_id"`
		Rating   int    `json:"rating"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	if req.Rating < 1 || req.Rating > 5 {
		http.Error(w, "rating must be 1-5", http.StatusBadRequest)
		return
	}
	ratings[req.Provider] = append(ratings[req.Provider], req.Rating)
	avg := 0.0
	if len(ratings[req.Provider]) > 0 {
		sum := 0
		for _, r := range ratings[req.Provider] {
			sum += r
		}
		avg = float64(sum) / float64(len(ratings[req.Provider]))
	}
	jsonResponse(w, http.StatusOK, map[string]interface{}{
		"provider": req.Provider,
		"average":  avg,
		"count":    len(ratings[req.Provider]),
	})
}

func handleGetReputation(w http.ResponseWriter, r *http.Request) {
	providerID := r.URL.Query().Get("provider_id")
	providerRatings := ratings[providerID]
	avg := 0.0
	if len(providerRatings) > 0 {
		sum := 0
		for _, r := range providerRatings {
			sum += r
		}
		avg = float64(sum) / float64(len(providerRatings))
	}
	jsonResponse(w, http.StatusOK, map[string]interface{}{
		"provider": providerID,
		"average":  avg,
		"count":    len(providerRatings),
	})
}

// ── Knowledge Base Endpoints ─────────────────────────────────────

func handleAssertFact(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Subject   string  `json:"subject"`
		Predicate string  `json:"predicate"`
		Object    string  `json:"object"`
		Confidence float32 `json:"confidence"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), http.StatusBadRequest)
		return
	}
	if req.Confidence == 0 {
		req.Confidence = 1.0
	}
	fact := AgentFact{
		Subject:    req.Subject,
		Predicate:  req.Predicate,
		Object:     req.Object,
		Confidence: req.Confidence,
	}
	agentFacts = append(agentFacts, fact)
	jsonResponse(w, http.StatusCreated, fact)
}

func handleQueryFacts(w http.ResponseWriter, r *http.Request) {
	subject := r.URL.Query().Get("subject")
	predicate := r.URL.Query().Get("predicate")

	var results []AgentFact
	for _, f := range agentFacts {
		if subject != "" && f.Subject != subject {
			continue
		}
		if predicate != "" && f.Predicate != predicate {
			continue
		}
		results = append(results, f)
	}
	if results == nil {
		results = []AgentFact{}
	}
	jsonResponse(w, http.StatusOK, results)
}

// ── Stats Endpoint ───────────────────────────────────────────────

func handleStats(w http.ResponseWriter, r *http.Request) {
	jsonResponse(w, http.StatusOK, map[string]interface{}{
		"transactions":  len(transactions),
		"accounts":      len(accounts),
		"mandates":      len(mandates),
		"escrows":       len(escrows),
		"streams":       len(streams),
		"rfps":          len(rfps),
		"proposals":     len(proposals),
		"negotiations":  len(negotiations),
		"knowledge_facts": len(agentFacts),
	})
}

func main() {
	// Account & mandate endpoints
	http.HandleFunc("/accounts", corsMiddleware(handleCreateAccount))
	http.HandleFunc("/accounts/fund", corsMiddleware(handleFundAccount))
	http.HandleFunc("/accounts/balance", corsMiddleware(handleGetBalance))
	http.HandleFunc("/mandates", corsMiddleware(handleIssueMandate))
	http.HandleFunc("/transfers", corsMiddleware(handleTransfer))
	http.HandleFunc("/transactions", corsMiddleware(handleListTransactions))

	// Settlement endpoints
	http.HandleFunc("/escrows", corsMiddleware(handleCreateEscrow))
	http.HandleFunc("/escrows/release", corsMiddleware(handleReleaseEscrow))
	http.HandleFunc("/escrows/refund", corsMiddleware(handleRefundEscrow))
	http.HandleFunc("/streams", corsMiddleware(handleCreateStream))
	http.HandleFunc("/streams/checkpoint", corsMiddleware(handleCheckpointStream))

	// Negotiation endpoints
	http.HandleFunc("/rfps", corsMiddleware(handleCreateRFP))
	http.HandleFunc("/proposals", corsMiddleware(handleSubmitProposal))
	http.HandleFunc("/rfps/close", corsMiddleware(handleCloseRFP))
	http.HandleFunc("/negotiations", corsMiddleware(handleCreateNegotiation))

	// Reputation
	http.HandleFunc("/reputation", corsMiddleware(handleGetReputation))
	http.HandleFunc("/reputation/rate", corsMiddleware(handleRateProvider))

	// Knowledge base (tpt-eve)
	http.HandleFunc("/facts", corsMiddleware(handleQueryFacts))
	http.HandleFunc("/facts/assert", corsMiddleware(handleAssertFact))

	// System
	http.HandleFunc("/stats", corsMiddleware(handleStats))

	log.Println("tpt-koinon control-plane listening on :8080")
	log.Fatal(http.ListenAndServe(":8080", nil))
}
