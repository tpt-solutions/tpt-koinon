package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"log/slog"
	"net/http"
	"os"
	"os/signal"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"

	"github.com/google/uuid"
	"github.com/tpt-solutions/tpt-koinon/control-plane/internal/database"
	"golang.org/x/time/rate"
)

	// ── Config ───────────────────────────────────────────────────────────

type Config struct {
	Port        string
	DatabaseURL string
	APIKey      string
	LogLevel    string
	CORSOrigin  string
}

func loadConfig() Config {
	apiKey := os.Getenv("API_KEY")
	if apiKey == "" {
		// In development, a default key is provided for convenience.
		// In production, API_KEY must be set explicitly.
		apiKey = "dev-key-12345"
	}
	return Config{
		Port:        getEnv("PORT", "8080"),
		DatabaseURL: getEnv("DATABASE_URL", ""),
		APIKey:      apiKey,
		LogLevel:    getEnv("LOG_LEVEL", "info"),
		CORSOrigin:  getEnv("CORS_ORIGIN", "http://localhost:3000"),
	}
}

func getEnv(key, fallback string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return fallback
}

// ── Types (integer nano-Koin, no floats) ───────────────────────────

type Account struct {
	ID      string `json:"id"`
	Balance int64  `json:"balance"`
	Nonce   uint64 `json:"nonce"`
}

type Mandate struct {
	ID        string `json:"id"`
	Principal string `json:"principal_id"`
	Agent     string `json:"agent_id"`
	MaxSpend  int64  `json:"max_spend"`
	Spent     int64  `json:"spent"`
	Status    string `json:"status"`
}

type Transaction struct {
	ID     string `json:"id"`
	Kind   string `json:"kind"`
	From   string `json:"from_account"`
	To     string `json:"to_account"`
	Amount int64  `json:"amount"`
	Nonce  uint64 `json:"nonce"`
}

type Escrow struct {
	ID       string `json:"id"`
	Buyer    string `json:"buyer_id"`
	Seller   string `json:"seller_id"`
	Platform string `json:"platform_id"`
	Price    int64  `json:"price"`
	Fee      int64  `json:"platform_fee"`
	State    string `json:"state"`
}

type StreamingPayment struct {
	ID             string    `json:"id"`
	Payer          string    `json:"payer_id"`
	Payee          string    `json:"payee_id"`
	RatePerSecond  int64     `json:"rate_per_second"`
	MaxTotal       int64     `json:"max_total"`
	TotalStreamed  int64     `json:"total_streamed"`
	State          string    `json:"state"`
	StartedAt      time.Time `json:"started_at"`
	LastCheckpoint time.Time `json:"last_checkpoint"`
}

type RFP struct {
	ID          string    `json:"id"`
	Requester   string    `json:"requester_id"`
	Description string    `json:"description"`
	Category    string    `json:"category"`
	MaxBudget   int64     `json:"max_budget"`
	Status      string    `json:"status"`
	Deadline    time.Time `json:"deadline"`
}

type Proposal struct {
	ID       string `json:"id"`
	RFPID    string `json:"rfp_id"`
	Provider string `json:"provider_id"`
	Price    int64  `json:"price"`
	Desc     string `json:"description"`
	Status   string `json:"status"`
}

type Negotiation struct {
	ID          string `json:"id"`
	Buyer       string `json:"buyer_id"`
	Seller      string `json:"seller_id"`
	Service     string `json:"service"`
	Outcome     string `json:"outcome,omitempty"`
	AgreedPrice int64  `json:"agreed_price,omitempty"`
}

type AgentFact struct {
	Subject    string  `json:"subject"`
	Predicate  string  `json:"predicate"`
	Object     string  `json:"object"`
	Confidence float32 `json:"confidence"`
}

type FiatTransaction struct {
	ID        string    `json:"id"`
	AccountID string    `json:"account_id"`
	Type      string    `json:"type"`
	Amount    int64     `json:"amount"`
	Status    string    `json:"status"`
	CreatedAt time.Time `json:"created_at"`
	Reference string    `json:"reference"`
}

// ── Pagination ──────────────────────────────────────────────────────

type PaginatedResponse struct {
	Data   interface{} `json:"data"`
	Total  int         `json:"total"`
	Limit  int         `json:"limit"`
	Offset int         `json:"offset"`
}

// ── Webhooks ────────────────────────────────────────────────────────

type Webhook struct {
	ID        string    `json:"id"`
	URL       string    `json:"url"`
	Events    []string  `json:"events"`
	Secret    string    `json:"secret"`
	Active    bool      `json:"active"`
	CreatedAt time.Time `json:"created_at"`
}

type WebhookEvent struct {
	ID         string      `json:"id"`
	WebhookID  string      `json:"webhook_id"`
	EventType  string      `json:"event_type"`
	Payload    interface{} `json:"payload"`
	Status     string      `json:"status"`
	CreatedAt  time.Time   `json:"created_at"`
}

// ── Audit ───────────────────────────────────────────────────────────

type AuditEntry struct {
	Timestamp       time.Time `json:"timestamp"`
	APIKey          string    `json:"api_key"`
	Method          string    `json:"method"`
	Path            string    `json:"path"`
	RequestBodyHash string    `json:"request_body_hash"`
	ResponseStatus  int       `json:"response_status"`
	DurationMS      int64     `json:"duration_ms"`
}

// ── Idempotency ─────────────────────────────────────────────────────

type cachedResponse struct {
	StatusCode int
	Body       []byte
	CreatedAt  time.Time
}

type auditResponseWriter struct {
	http.ResponseWriter
	statusCode int
}

func (aw *auditResponseWriter) WriteHeader(code int) {
	aw.statusCode = code
	aw.ResponseWriter.WriteHeader(code)
}

type recordingWriter struct {
	http.ResponseWriter
	statusCode    int
	body          bytes.Buffer
	headerWritten bool
}

func (rw *recordingWriter) WriteHeader(code int) {
	if !rw.headerWritten {
		rw.statusCode = code
		rw.headerWritten = true
	}
	rw.ResponseWriter.WriteHeader(code)
}

func (rw *recordingWriter) Write(b []byte) (int, error) {
	rw.body.Write(b)
	return rw.ResponseWriter.Write(b)
}

const maxIdempotencyCacheSize = 10000

// ── Thread-safe store ──────────────────────────────────────────────

type Store struct {
	mu               sync.RWMutex
	accounts         map[string]*Account
	mandates         map[string]*Mandate
	transactions     []Transaction
	escrows          map[string]*Escrow
	streams          map[string]*StreamingPayment
	rfps             map[string]*RFP
	proposals        map[string]*Proposal
	negotiations     map[string]*Negotiation
	agentFacts       []AgentFact
	ratings          map[string][]int
	fiatTransactions []FiatTransaction
	apiKeys          map[string]bool
	idempotencyCache map[string]*cachedResponse
	auditLog         []AuditEntry
	rateLimiters     sync.Map
	webhooks         map[string]*Webhook
	webhookEvents    []WebhookEvent
	rateLimitRPS     int
}

func NewStore(apiKey string) *Store {
	return &Store{
		accounts:         make(map[string]*Account),
		mandates:         make(map[string]*Mandate),
		transactions:     make([]Transaction, 0),
		escrows:          make(map[string]*Escrow),
		streams:          make(map[string]*StreamingPayment),
		rfps:             make(map[string]*RFP),
		proposals:        make(map[string]*Proposal),
		negotiations:     make(map[string]*Negotiation),
		agentFacts:       make([]AgentFact, 0),
		ratings:          make(map[string][]int),
		fiatTransactions: make([]FiatTransaction, 0),
		apiKeys:          map[string]bool{apiKey: true},
		idempotencyCache: make(map[string]*cachedResponse),
		webhooks:         make(map[string]*Webhook),
		webhookEvents:    make([]WebhookEvent, 0),
		rateLimitRPS:     100,
	}
}

func (s *Store) getRateLimiter(ip string) *rate.Limiter {
	limiter, _ := s.rateLimiters.LoadOrStore(ip, rate.NewLimiter(rate.Limit(s.rateLimitRPS), s.rateLimitRPS))
	return limiter.(*rate.Limiter)
}

// ── Helpers ────────────────────────────────────────────────────────

var logger *slog.Logger

var nonAlphanumeric = regexp.MustCompile(`[^a-zA-Z0-9 _.\-/@:+=()\[\]{}|,;!?&%$#*~']`)

func sanitize(s string) string {
	return strings.TrimSpace(nonAlphanumeric.ReplaceAllString(s, ""))
}

func init() {
	level := slog.LevelInfo
	if l := os.Getenv("LOG_LEVEL"); l != "" {
		switch strings.ToLower(l) {
		case "debug":
			level = slog.LevelDebug
		case "warn":
			level = slog.LevelWarn
		case "error":
			level = slog.LevelError
		}
	}
	logger = slog.New(slog.NewJSONHandler(os.Stdout, &slog.HandlerOptions{Level: level}))
}

func jsonError(w http.ResponseWriter, status int, msg string) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(map[string]string{"error": msg})
}

func jsonResponse(w http.ResponseWriter, status int, v interface{}) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	if err := json.NewEncoder(w).Encode(v); err != nil {
		logger.Error("json encode failed", "error", err)
	}
}

func nextNonce(acct *Account) uint64 {
	acct.Nonce++
	return acct.Nonce
}

func nextTxNonce(s *Store) uint64 {
	return uint64(len(s.transactions) + 1)
}

func parsePagination(r *http.Request) (limit, offset int) {
	limit = 50
	offset = 0
	if v := r.URL.Query().Get("limit"); v != "" {
		if n, err := strconv.Atoi(v); err == nil && n > 0 {
			limit = n
		}
	}
	if limit > 200 {
		limit = 200
	}
	if v := r.URL.Query().Get("offset"); v != "" {
		if n, err := strconv.Atoi(v); err == nil && n >= 0 {
			offset = n
		}
	}
	return
}

func paginateSlice[T any](data []T, total, limit, offset int) []T {
	if offset > total {
		offset = total
	}
	end := offset + limit
	if end > total {
		end = total
	}
	if offset >= end {
		return []T{}
	}
	return data[offset:end]
}

// ── Middleware ──────────────────────────────────────────────────────

func corsMiddleware(allowedOrigin string) func(http.HandlerFunc) http.HandlerFunc {
	return func(next http.HandlerFunc) http.HandlerFunc {
		return func(w http.ResponseWriter, r *http.Request) {
			origin := allowedOrigin
			if origin == "*" {
				origin = r.Header.Get("Origin")
				if origin == "" {
					origin = "*"
				}
			}
			w.Header().Set("Access-Control-Allow-Origin", origin)
			w.Header().Set("Access-Control-Allow-Methods", "GET, POST, PUT, OPTIONS")
			w.Header().Set("Access-Control-Allow-Headers", "Content-Type, X-API-Key, Idempotency-Key")
			if r.Method == http.MethodOptions {
				w.WriteHeader(http.StatusNoContent)
				return
			}
			next(w, r)
		}
	}
}

func withRequestID(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		requestID := r.Header.Get("X-Request-ID")
		if requestID == "" {
			requestID = uuid.New().String()
		}
		w.Header().Set("X-Request-ID", requestID)
		logger.Info("request", "method", r.Method, "path", r.URL.Path, "request_id", requestID)
		next(w, r)
	}
}

func withAPIKey(s *Store, next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/health" {
			next(w, r)
			return
		}
		key := r.Header.Get("X-API-Key")
		if key == "" {
			jsonError(w, http.StatusUnauthorized, "missing API key")
			return
		}
		s.mu.RLock()
		valid := s.apiKeys[key]
		s.mu.RUnlock()
		if !valid {
			jsonError(w, http.StatusUnauthorized, "invalid API key")
			return
		}
		next(w, r)
	}
}

func withIdempotency(s *Store, next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		key := r.Header.Get("Idempotency-Key")
		if key == "" || r.Method != http.MethodPost {
			next(w, r)
			return
		}
		s.mu.RLock()
		if cached, ok := s.idempotencyCache[key]; ok {
			s.mu.RUnlock()
			w.Header().Set("Content-Type", "application/json")
			w.WriteHeader(cached.StatusCode)
			w.Write(cached.Body)
			return
		}
		s.mu.RUnlock()
		rec := &recordingWriter{ResponseWriter: w, statusCode: http.StatusOK}
		next(rec, r)
		s.mu.Lock()
		if len(s.idempotencyCache) >= maxIdempotencyCacheSize {
			s.idempotencyCache = make(map[string]*cachedResponse)
		}
		s.idempotencyCache[key] = &cachedResponse{
			StatusCode: rec.statusCode,
			Body:       rec.body.Bytes(),
		}
		s.mu.Unlock()
	}
}

func requireMethod(r *http.Request, method string) bool {
	return r.Method == method
}

func rateLimitMiddleware(s *Store) func(http.HandlerFunc) http.HandlerFunc {
	return func(next http.HandlerFunc) http.HandlerFunc {
		return func(w http.ResponseWriter, r *http.Request) {
			ip := r.RemoteAddr
			if idx := strings.LastIndex(ip, ":"); idx >= 0 {
				ip = ip[:idx]
			}
			limiter := s.getRateLimiter(ip)
			if !limiter.Allow() {
				jsonError(w, http.StatusTooManyRequests, "rate limit exceeded")
				return
			}
			next(w, r)
		}
	}
}

func handleAddAPIKey(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Key string `json:"key"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Key == "" {
			jsonError(w, http.StatusBadRequest, "key is required")
			return
		}
		key := sanitize(req.Key)
		if key == "" {
			jsonError(w, http.StatusBadRequest, "key is required")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		s.apiKeys[key] = true
		logger.Info("API key added")
		jsonResponse(w, http.StatusCreated, map[string]string{"status": "added"})
	}
}

func handleRevokeAPIKey(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		key := r.URL.Query().Get("key")
		if key == "" {
			jsonError(w, http.StatusBadRequest, "key query param required")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.apiKeys[key]; !ok {
			jsonError(w, http.StatusNotFound, "key not found")
			return
		}
		delete(s.apiKeys, key)
		logger.Info("API key revoked")
		jsonResponse(w, http.StatusOK, map[string]string{"status": "revoked"})
	}
}

// ── Health ─────────────────────────────────────────────────────────

func handleHealth(db *database.DB) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		dbStatus := "not connected"
		if db != nil && db.IsConnected() {
			dbStatus = "connected"
		}
		jsonResponse(w, http.StatusOK, map[string]string{
			"status":   "ok",
			"database": dbStatus,
		})
	}
}

// ── Account Endpoints ──────────────────────────────────────────────

func handleCreateAccount(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		id := uuid.New().String()
		s.accounts[id] = &Account{ID: id, Balance: 0}
		jsonResponse(w, http.StatusCreated, s.accounts[id])
	}
}

func handleFundAccount(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			AccountID string `json:"account_id"`
			Amount    int64  `json:"amount"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Amount <= 0 {
			jsonError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		acct, ok := s.accounts[req.AccountID]
		if !ok {
			jsonError(w, http.StatusNotFound, "account not found")
			return
		}
		acct.Balance += req.Amount
		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "Deposit",
			From:   "00000000-0000-0000-0000-000000000000",
			To:     req.AccountID,
			Amount: req.Amount,
			Nonce:  nextNonce(acct),
		}
		s.transactions = append(s.transactions, tx)
		jsonResponse(w, http.StatusOK, acct)
	}
}

func handleIssueMandate(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Principal string `json:"principal_id"`
			Agent     string `json:"agent_id"`
			MaxSpend  int64  `json:"max_spend"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.MaxSpend <= 0 {
			jsonError(w, http.StatusBadRequest, "max_spend must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.accounts[req.Principal]; !ok {
			jsonError(w, http.StatusNotFound, "principal account not found")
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
		s.mandates[id] = mandate
		jsonResponse(w, http.StatusCreated, mandate)
	}
}

func handleTransfer(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			From   string `json:"from_account"`
			To     string `json:"to_account"`
			Amount int64  `json:"amount"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Amount <= 0 {
			jsonError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		fromAcct, ok := s.accounts[req.From]
		if !ok {
			jsonError(w, http.StatusNotFound, "source account not found")
			return
		}
		toAcct, ok := s.accounts[req.To]
		if !ok {
			jsonError(w, http.StatusNotFound, "destination account not found")
			return
		}
		if fromAcct.Balance < req.Amount {
			jsonError(w, http.StatusBadRequest, "insufficient balance")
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
			Nonce:  nextNonce(fromAcct),
		}
		s.transactions = append(s.transactions, tx)
		jsonResponse(w, http.StatusOK, map[string]string{"transaction_id": tx.ID})
	}
}

func handleGetBalance(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		accountID := r.URL.Query().Get("account_id")
		s.mu.RLock()
		acct, ok := s.accounts[accountID]
		s.mu.RUnlock()
		if !ok {
			jsonError(w, http.StatusNotFound, "account not found")
			return
		}
		jsonResponse(w, http.StatusOK, acct)
	}
}

func handleListTransactions(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		fromAccount := r.URL.Query().Get("from_account")
		toAccount := r.URL.Query().Get("to_account")
		kind := r.URL.Query().Get("kind")
		s.mu.RLock()
		defer s.mu.RUnlock()
		var results []Transaction
		for _, tx := range s.transactions {
			if fromAccount != "" && tx.From != fromAccount {
				continue
			}
			if toAccount != "" && tx.To != toAccount {
				continue
			}
			if kind != "" && tx.Kind != kind {
				continue
			}
			results = append(results, tx)
		}
		if results == nil {
			results = []Transaction{}
		}
		filteredTotal := len(results)
		data := paginateSlice(results, filteredTotal, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  filteredTotal,
			Limit:  limit,
			Offset: offset,
		})
	}
}

// ── Escrow Endpoints ───────────────────────────────────────────────

func handleCreateEscrow(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Buyer  string `json:"buyer_id"`
			Seller string `json:"seller_id"`
			Price  int64  `json:"price"`
			Fee    int64  `json:"platform_fee"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Price <= 0 {
			jsonError(w, http.StatusBadRequest, "price must be positive")
			return
		}
		if req.Fee < 0 {
			jsonError(w, http.StatusBadRequest, "fee must not be negative")
			return
		}
		if req.Fee > req.Price {
			jsonError(w, http.StatusBadRequest, "fee exceeds price")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.accounts[req.Buyer]; !ok {
			jsonError(w, http.StatusNotFound, "buyer account not found")
			return
		}
		if _, ok := s.accounts[req.Seller]; !ok {
			jsonError(w, http.StatusNotFound, "seller account not found")
			return
		}
		if req.Buyer == req.Seller {
			jsonError(w, http.StatusBadRequest, "buyer and seller must differ")
			return
		}
		buyer := s.accounts[req.Buyer]
		if buyer.Balance < req.Price {
			jsonError(w, http.StatusBadRequest, "insufficient buyer balance")
			return
		}

		platformID := "treasury"
		if _, ok := s.accounts[platformID]; !ok {
			s.accounts[platformID] = &Account{ID: platformID, Balance: 0}
		}
		platform := s.accounts[platformID]
		buyer.Balance -= req.Price
		platform.Balance += req.Price

		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "EscrowLock",
			From:   req.Buyer,
			To:     platformID,
			Amount: req.Price,
			Nonce:  nextNonce(buyer),
		}
		s.transactions = append(s.transactions, tx)

		escrow := &Escrow{
			ID:       uuid.New().String(),
			Buyer:    req.Buyer,
			Seller:   req.Seller,
			Platform: platformID,
			Price:    req.Price,
			Fee:      req.Fee,
			State:    "Pending",
		}
		s.escrows[escrow.ID] = escrow
		jsonResponse(w, http.StatusCreated, escrow)
	}
}

func handleReleaseEscrow(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		escrowID := r.URL.Query().Get("escrow_id")
		s.mu.Lock()
		defer s.mu.Unlock()
		esc, ok := s.escrows[escrowID]
		if !ok {
			jsonError(w, http.StatusNotFound, "escrow not found")
			return
		}
		if esc.State != "Pending" {
			jsonError(w, http.StatusBadRequest, "escrow is not pending")
			return
		}
		platform, ok := s.accounts[esc.Platform]
		if !ok || platform.Balance < esc.Price {
			jsonError(w, http.StatusBadRequest, "insufficient escrow platform balance")
			return
		}
		sellerProceeds := esc.Price - esc.Fee
		platform.Balance -= esc.Price
		if seller, ok := s.accounts[esc.Seller]; ok {
			seller.Balance += sellerProceeds
		}
		platform.Balance += esc.Fee
		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "EscrowRelease",
			From:   esc.Platform,
			To:     esc.Seller,
			Amount: sellerProceeds,
			Nonce:  nextNonce(platform),
		}
		s.transactions = append(s.transactions, tx)
		esc.State = "Released"
		jsonResponse(w, http.StatusOK, esc)

		// Dispatch webhooks asynchronously after lock is released
		go func() {
			time.Sleep(10 * time.Millisecond) // wait for defer unlock
			dispatchWebhooks(s, "escrow.released", esc)
		}()
	}
}

func handleRefundEscrow(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		escrowID := r.URL.Query().Get("escrow_id")
		s.mu.Lock()
		defer s.mu.Unlock()
		esc, ok := s.escrows[escrowID]
		if !ok {
			jsonError(w, http.StatusNotFound, "escrow not found")
			return
		}
		if esc.State != "Pending" {
			jsonError(w, http.StatusBadRequest, "escrow is not pending")
			return
		}
		platform, ok := s.accounts[esc.Platform]
		if !ok || platform.Balance < esc.Price {
			jsonError(w, http.StatusBadRequest, "insufficient escrow platform balance for refund")
			return
		}
		buyer, ok := s.accounts[esc.Buyer]
		if !ok {
			jsonError(w, http.StatusNotFound, "buyer account not found")
			return
		}
		platform.Balance -= esc.Price
		buyer.Balance += esc.Price
		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "EscrowRefund",
			From:   esc.Platform,
			To:     esc.Buyer,
			Amount: esc.Price,
			Nonce:  nextNonce(platform),
		}
		s.transactions = append(s.transactions, tx)
		esc.State = "Refunded"
		jsonResponse(w, http.StatusOK, esc)
	}
}

// ── Streaming Payment Endpoints ────────────────────────────────────

func handleCreateStream(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Payer         string `json:"payer_id"`
			Payee         string `json:"payee_id"`
			RatePerSecond int64  `json:"rate_per_second"`
			MaxTotal      int64  `json:"max_total"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.RatePerSecond <= 0 {
			jsonError(w, http.StatusBadRequest, "rate must be positive")
			return
		}
		if req.MaxTotal <= 0 {
			jsonError(w, http.StatusBadRequest, "max_total must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.accounts[req.Payer]; !ok {
			jsonError(w, http.StatusNotFound, "payer account not found")
			return
		}
		if _, ok := s.accounts[req.Payee]; !ok {
			jsonError(w, http.StatusNotFound, "payee account not found")
			return
		}
		now := time.Now()
		stream := &StreamingPayment{
			ID:             uuid.New().String(),
			Payer:          req.Payer,
			Payee:          req.Payee,
			RatePerSecond:  req.RatePerSecond,
			MaxTotal:       req.MaxTotal,
			TotalStreamed:  0,
			State:          "Active",
			StartedAt:      now,
			LastCheckpoint: now,
		}
		s.streams[stream.ID] = stream
		jsonResponse(w, http.StatusCreated, stream)
	}
}

func handleCheckpointStream(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		streamID := r.URL.Query().Get("stream_id")
		s.mu.Lock()
		defer s.mu.Unlock()
		stream, ok := s.streams[streamID]
		if !ok {
			jsonError(w, http.StatusNotFound, "stream not found")
			return
		}
		if stream.State != "Active" {
			jsonError(w, http.StatusBadRequest, "stream is not active")
			return
		}
		now := time.Now()
		elapsed := now.Sub(stream.LastCheckpoint).Seconds()
		if elapsed <= 0 {
			jsonResponse(w, http.StatusOK, map[string]interface{}{
				"stream":      stream,
				"amount":      0,
				"transferred": false,
			})
			return
		}
		amount := stream.RatePerSecond * int64(elapsed)
		remaining := stream.MaxTotal - stream.TotalStreamed
		if amount > remaining {
			amount = remaining
		}
		if amount <= 0 {
			jsonResponse(w, http.StatusOK, map[string]interface{}{
				"stream":      stream,
				"amount":      0,
				"transferred": false,
			})
			return
		}

		payer, payerOk := s.accounts[stream.Payer]
		payee, payeeOk := s.accounts[stream.Payee]
		transferred := false
		if payerOk && payeeOk && payer.Balance >= amount {
			payer.Balance -= amount
			payee.Balance += amount
			tx := Transaction{
				ID:     uuid.New().String(),
				Kind:   "StreamPayment",
				From:   stream.Payer,
				To:     stream.Payee,
				Amount: amount,
				Nonce:  nextNonce(payer),
			}
			s.transactions = append(s.transactions, tx)
			transferred = true
		}

		stream.TotalStreamed += amount
		stream.LastCheckpoint = now
		if stream.TotalStreamed >= stream.MaxTotal {
			stream.State = "Terminated"
		}
		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"stream":      stream,
			"amount":      amount,
			"transferred": transferred,
		})
	}
}

// ── RFP & Proposal Endpoints ───────────────────────────────────────

func handleCreateRFP(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Requester   string `json:"requester_id"`
			Description string `json:"description"`
			Category    string `json:"category"`
			MaxBudget   int64  `json:"max_budget"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.MaxBudget <= 0 {
			jsonError(w, http.StatusBadRequest, "max_budget must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		rfp := &RFP{
			ID:          uuid.New().String(),
			Requester:   req.Requester,
			Description: sanitize(req.Description),
			Category:    sanitize(req.Category),
			MaxBudget:   req.MaxBudget,
			Status:      "Open",
			Deadline:    time.Now().Add(24 * time.Hour),
		}
		s.rfps[rfp.ID] = rfp
		jsonResponse(w, http.StatusCreated, rfp)
	}
}

func handleSubmitProposal(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			RFPID    string `json:"rfp_id"`
			Provider string `json:"provider_id"`
			Price    int64  `json:"price"`
			Desc     string `json:"description"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Price <= 0 {
			jsonError(w, http.StatusBadRequest, "price must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		rfp, ok := s.rfps[req.RFPID]
		if !ok {
			jsonError(w, http.StatusNotFound, "RFP not found")
			return
		}
		if rfp.Status != "Open" {
			jsonError(w, http.StatusBadRequest, "RFP is not open")
			return
		}
		proposal := &Proposal{
			ID:       uuid.New().String(),
			RFPID:    req.RFPID,
			Provider: req.Provider,
			Price:    req.Price,
			Desc:     sanitize(req.Desc),
			Status:   "Submitted",
		}
		s.proposals[proposal.ID] = proposal
		jsonResponse(w, http.StatusCreated, proposal)
	}
}

func handleCloseRFP(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		rfpID := r.URL.Query().Get("rfp_id")
		s.mu.Lock()
		defer s.mu.Unlock()
		rfp, ok := s.rfps[rfpID]
		if !ok {
			jsonError(w, http.StatusNotFound, "RFP not found")
			return
		}
		rfp.Status = "Closed"
		jsonResponse(w, http.StatusOK, rfp)
	}
}

func handleAcceptProposal(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			ProposalID string `json:"proposal_id"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		proposal, ok := s.proposals[req.ProposalID]
		if !ok {
			jsonError(w, http.StatusNotFound, "proposal not found")
			return
		}
		if proposal.Status != "Submitted" {
			jsonError(w, http.StatusBadRequest, "proposal is not in Submitted state")
			return
		}
		proposal.Status = "Accepted"
		if rfp, ok := s.rfps[proposal.RFPID]; ok {
			rfp.Status = "Awarded"
		}
		jsonResponse(w, http.StatusOK, proposal)
	}
}

func handleRejectProposal(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			ProposalID string `json:"proposal_id"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		proposal, ok := s.proposals[req.ProposalID]
		if !ok {
			jsonError(w, http.StatusNotFound, "proposal not found")
			return
		}
		if proposal.Status != "Submitted" {
			jsonError(w, http.StatusBadRequest, "proposal is not in Submitted state")
			return
		}
		proposal.Status = "Rejected"
		jsonResponse(w, http.StatusOK, proposal)
	}
}

// ── Negotiation Endpoints ──────────────────────────────────────────

func handleCreateNegotiation(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Buyer   string `json:"buyer_id"`
			Seller  string `json:"seller_id"`
			Service string `json:"service"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		neg := &Negotiation{
			ID:      uuid.New().String(),
			Buyer:   req.Buyer,
			Seller:  req.Seller,
			Service: sanitize(req.Service),
		}
		s.negotiations[neg.ID] = neg
		jsonResponse(w, http.StatusCreated, neg)
	}
}

func handleConcludeNegotiation(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			NegotiationID string `json:"negotiation_id"`
			Outcome       string `json:"outcome"`
			AgreedPrice   int64  `json:"agreed_price"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		neg, ok := s.negotiations[req.NegotiationID]
		if !ok {
			jsonError(w, http.StatusNotFound, "negotiation not found")
			return
		}
		neg.Outcome = req.Outcome
		neg.AgreedPrice = req.AgreedPrice
		jsonResponse(w, http.StatusOK, neg)
	}
}

// ── Reputation Endpoints ───────────────────────────────────────────

func handleRateProvider(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Provider string `json:"provider_id"`
			Rating   int    `json:"rating"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Rating < 1 || req.Rating > 5 {
			jsonError(w, http.StatusBadRequest, "rating must be 1-5")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		s.ratings[req.Provider] = append(s.ratings[req.Provider], req.Rating)
		sum := 0
		for _, r := range s.ratings[req.Provider] {
			sum += r
		}
		avg := float64(sum) / float64(len(s.ratings[req.Provider]))
		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"provider": req.Provider,
			"average":  avg,
			"count":    len(s.ratings[req.Provider]),
		})
	}
}

func handleGetReputation(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		providerID := r.URL.Query().Get("provider_id")
		s.mu.RLock()
		defer s.mu.RUnlock()
		providerRatings := s.ratings[providerID]
		sum := 0
		for _, r := range providerRatings {
			sum += r
		}
		avg := 0.0
		if len(providerRatings) > 0 {
			avg = float64(sum) / float64(len(providerRatings))
		}
		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"provider": providerID,
			"average":  avg,
			"count":    len(providerRatings),
		})
	}
}

// ── Knowledge Base Endpoints ───────────────────────────────────────

func handleAssertFact(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			Subject    string  `json:"subject"`
			Predicate  string  `json:"predicate"`
			Object     string  `json:"object"`
			Confidence float32 `json:"confidence"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Confidence == 0 {
			req.Confidence = 1.0
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		fact := AgentFact{
			Subject:    sanitize(req.Subject),
			Predicate:  sanitize(req.Predicate),
			Object:     sanitize(req.Object),
			Confidence: req.Confidence,
		}
		s.agentFacts = append(s.agentFacts, fact)
		jsonResponse(w, http.StatusCreated, fact)
	}
}

func handleQueryFacts(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		subject := r.URL.Query().Get("subject")
		predicate := r.URL.Query().Get("predicate")
		s.mu.RLock()
		defer s.mu.RUnlock()
		var results []AgentFact
		for _, f := range s.agentFacts {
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
		total := len(results)
		data := paginateSlice(results, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

// ── Fiat Bridge Endpoints ──────────────────────────────────────────

func handleFiatOnRamp(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			AccountID string `json:"account_id"`
			Amount    int64  `json:"amount"`
			Reference string `json:"reference"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Amount <= 0 {
			jsonError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		acct, ok := s.accounts[req.AccountID]
		if !ok {
			jsonError(w, http.StatusNotFound, "account not found")
			return
		}
		ref := sanitize(req.Reference)
		acct.Balance += req.Amount
		ft := FiatTransaction{
			ID:        uuid.New().String(),
			AccountID: req.AccountID,
			Type:      "on-ramp",
			Amount:    req.Amount,
			Status:    "completed",
			CreatedAt: time.Now(),
			Reference: ref,
		}
		s.fiatTransactions = append(s.fiatTransactions, ft)
		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "FiatDeposit",
			From:   "00000000-0000-0000-0000-000000000000",
			To:     req.AccountID,
			Amount: req.Amount,
			Nonce:  nextNonce(acct),
		}
		s.transactions = append(s.transactions, tx)
		jsonResponse(w, http.StatusOK, ft)
	}
}

func handleFiatOffRamp(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			AccountID string `json:"account_id"`
			Amount    int64  `json:"amount"`
			Reference string `json:"reference"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Amount <= 0 {
			jsonError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		acct, ok := s.accounts[req.AccountID]
		if !ok {
			jsonError(w, http.StatusNotFound, "account not found")
			return
		}
		if acct.Balance < req.Amount {
			jsonError(w, http.StatusBadRequest, "insufficient balance")
			return
		}
		ref := sanitize(req.Reference)
		acct.Balance -= req.Amount
		ft := FiatTransaction{
			ID:        uuid.New().String(),
			AccountID: req.AccountID,
			Type:      "off-ramp",
			Amount:    req.Amount,
			Status:    "completed",
			CreatedAt: time.Now(),
			Reference: ref,
		}
		s.fiatTransactions = append(s.fiatTransactions, ft)
		tx := Transaction{
			ID:     uuid.New().String(),
			Kind:   "FiatWithdrawal",
			From:   req.AccountID,
			To:     "00000000-0000-0000-0000-000000000000",
			Amount: req.Amount,
			Nonce:  nextNonce(acct),
		}
		s.transactions = append(s.transactions, tx)
		jsonResponse(w, http.StatusOK, ft)
	}
}

func handleListFiatTransactions(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		accountID := r.URL.Query().Get("account_id")
		s.mu.RLock()
		defer s.mu.RUnlock()
		var results []FiatTransaction
		for _, ft := range s.fiatTransactions {
			if accountID != "" && ft.AccountID != accountID {
				continue
			}
			results = append(results, ft)
		}
		if results == nil {
			results = []FiatTransaction{}
		}
		total := len(results)
		data := paginateSlice(results, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

// ── List/Dispatch Handlers ─────────────────────────────────────────

func handleListMandates(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		agentID := r.URL.Query().Get("agent_id")
		status := r.URL.Query().Get("status")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*Mandate, 0, len(s.mandates))
		for _, m := range s.mandates {
			if agentID != "" && m.Agent != agentID {
				continue
			}
			if status != "" && m.Status != status {
				continue
			}
			result = append(result, m)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleListEscrows(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		buyerID := r.URL.Query().Get("buyer_id")
		sellerID := r.URL.Query().Get("seller_id")
		state := r.URL.Query().Get("state")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*Escrow, 0, len(s.escrows))
		for _, e := range s.escrows {
			if buyerID != "" && e.Buyer != buyerID {
				continue
			}
			if sellerID != "" && e.Seller != sellerID {
				continue
			}
			if state != "" && e.State != state {
				continue
			}
			result = append(result, e)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleListStreams(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		payerID := r.URL.Query().Get("payer_id")
		payeeID := r.URL.Query().Get("payee_id")
		state := r.URL.Query().Get("state")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*StreamingPayment, 0, len(s.streams))
		for _, st := range s.streams {
			if payerID != "" && st.Payer != payerID {
				continue
			}
			if payeeID != "" && st.Payee != payeeID {
				continue
			}
			if state != "" && st.State != state {
				continue
			}
			result = append(result, st)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleListRFPs(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		requesterID := r.URL.Query().Get("requester_id")
		status := r.URL.Query().Get("status")
		category := r.URL.Query().Get("category")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*RFP, 0, len(s.rfps))
		for _, rf := range s.rfps {
			if requesterID != "" && rf.Requester != requesterID {
				continue
			}
			if status != "" && rf.Status != status {
				continue
			}
			if category != "" && rf.Category != category {
				continue
			}
			result = append(result, rf)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleListProposals(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		rfpID := r.URL.Query().Get("rfp_id")
		providerID := r.URL.Query().Get("provider_id")
		status := r.URL.Query().Get("status")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*Proposal, 0, len(s.proposals))
		for _, p := range s.proposals {
			if rfpID != "" && p.RFPID != rfpID {
				continue
			}
			if providerID != "" && p.Provider != providerID {
				continue
			}
			if status != "" && p.Status != status {
				continue
			}
			result = append(result, p)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleListNegotiations(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		buyerID := r.URL.Query().Get("buyer_id")
		sellerID := r.URL.Query().Get("seller_id")
		outcome := r.URL.Query().Get("outcome")
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*Negotiation, 0, len(s.negotiations))
		for _, n := range s.negotiations {
			if buyerID != "" && n.Buyer != buyerID {
				continue
			}
			if sellerID != "" && n.Seller != sellerID {
				continue
			}
			if outcome != "" && n.Outcome != outcome {
				continue
			}
			result = append(result, n)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleAccounts(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			limit, offset := parsePagination(r)
			minBalance := r.URL.Query().Get("min_balance")
			s.mu.RLock()
			defer s.mu.RUnlock()
			result := make([]*Account, 0, len(s.accounts))
			for _, a := range s.accounts {
				if minBalance != "" {
					if mb, err := strconv.ParseInt(minBalance, 10, 64); err == nil && a.Balance < mb {
						continue
					}
				}
				result = append(result, a)
			}
			total := len(result)
			data := paginateSlice(result, total, limit, offset)
			jsonResponse(w, http.StatusOK, PaginatedResponse{
				Data:   data,
				Total:  total,
				Limit:  limit,
				Offset: offset,
			})
			return
		}
		handleCreateAccount(s)(w, r)
	}
}

func handleMandates(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListMandates(s)(w, r)
			return
		}
		handleIssueMandate(s)(w, r)
	}
}

func handleEscrows(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListEscrows(s)(w, r)
			return
		}
		handleCreateEscrow(s)(w, r)
	}
}

func handleStreams(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListStreams(s)(w, r)
			return
		}
		handleCreateStream(s)(w, r)
	}
}

func handleRFPs(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListRFPs(s)(w, r)
			return
		}
		handleCreateRFP(s)(w, r)
	}
}

func handleProposals(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListProposals(s)(w, r)
			return
		}
		handleSubmitProposal(s)(w, r)
	}
}

func handleNegotiations(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method == http.MethodGet {
			handleListNegotiations(s)(w, r)
			return
		}
		handleCreateNegotiation(s)(w, r)
	}
}

// ── Stats ──────────────────────────────────────────────────────────

func handleStats(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		s.mu.RLock()
		defer s.mu.RUnlock()
		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"transactions":    len(s.transactions),
			"accounts":        len(s.accounts),
			"mandates":        len(s.mandates),
			"escrows":         len(s.escrows),
			"streams":         len(s.streams),
			"rfps":            len(s.rfps),
			"proposals":       len(s.proposals),
			"negotiations":    len(s.negotiations),
			"knowledge_facts": len(s.agentFacts),
		})
	}
}

// ── Webhook Endpoints ──────────────────────────────────────────────

func handleCreateWebhook(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			URL    string   `json:"url"`
			Events []string `json:"events"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.URL == "" {
			jsonError(w, http.StatusBadRequest, "url is required")
			return
		}
		s.mu.Lock()
		defer s.mu.Unlock()
		wh := &Webhook{
			ID:        uuid.New().String(),
			URL:       sanitize(req.URL),
			Events:    req.Events,
			Secret:    uuid.New().String(),
			Active:    true,
			CreatedAt: time.Now(),
		}
		s.webhooks[wh.ID] = wh
		jsonResponse(w, http.StatusCreated, wh)
	}
}

func handleListWebhooks(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		limit, offset := parsePagination(r)
		s.mu.RLock()
		defer s.mu.RUnlock()
		result := make([]*Webhook, 0, len(s.webhooks))
		for _, wh := range s.webhooks {
			result = append(result, wh)
		}
		total := len(result)
		data := paginateSlice(result, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleDeleteWebhook(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		webhookID := r.URL.Query().Get("webhook_id")
		s.mu.Lock()
		defer s.mu.Unlock()
		if _, ok := s.webhooks[webhookID]; !ok {
			jsonError(w, http.StatusNotFound, "webhook not found")
			return
		}
		delete(s.webhooks, webhookID)
		jsonResponse(w, http.StatusOK, map[string]string{"status": "deleted"})
	}
}

func dispatchWebhooks(s *Store, eventType string, payload interface{}) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, wh := range s.webhooks {
		if !wh.Active {
			continue
		}
		matched := false
		for _, e := range wh.Events {
			if e == eventType || e == "*" {
				matched = true
				break
			}
		}
		if !matched {
			continue
		}
		event := WebhookEvent{
			ID:        uuid.New().String(),
			WebhookID: wh.ID,
			EventType: eventType,
			Payload:   payload,
			Status:    "pending",
			CreatedAt: time.Now(),
		}
		s.webhookEvents = append(s.webhookEvents, event)
		go func(url string, evt WebhookEvent) {
			body, _ := json.Marshal(evt)
			resp, err := http.Post(url, "application/json", bytes.NewReader(body))
			if err != nil {
				logger.Error("webhook delivery failed", "url", url, "error", err)
				return
			}
			defer resp.Body.Close()
			logger.Info("webhook delivered", "url", url, "event", evt.EventType, "status", resp.StatusCode)
		}(wh.URL, event)
	}
}

// ── Policy Simulation Endpoint ─────────────────────────────────────

func handleSimulateTransfer(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if !requireMethod(r, http.MethodPost) {
			jsonError(w, http.StatusMethodNotAllowed, "method not allowed")
			return
		}
		var req struct {
			MandateID string `json:"mandate_id"`
			Amount    int64  `json:"amount"`
		}
		if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
			jsonError(w, http.StatusBadRequest, "invalid request body")
			return
		}
		if req.Amount <= 0 {
			jsonError(w, http.StatusBadRequest, "amount must be positive")
			return
		}
		s.mu.RLock()
		defer s.mu.RUnlock()
		mandate, ok := s.mandates[req.MandateID]
		if !ok {
			jsonResponse(w, http.StatusOK, map[string]interface{}{
				"authorized": false,
				"reason":     "mandate not found",
			})
			return
		}
		if mandate.Status != "active" {
			jsonResponse(w, http.StatusOK, map[string]interface{}{
				"authorized": false,
				"reason":     fmt.Sprintf("mandate status is %s", mandate.Status),
			})
			return
		}
		remaining := mandate.MaxSpend - mandate.Spent
		if req.Amount > remaining {
			jsonResponse(w, http.StatusOK, map[string]interface{}{
				"authorized": false,
				"reason":     fmt.Sprintf("insufficient budget: requested %d, remaining %d", req.Amount, remaining),
			})
			return
		}
		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"authorized": true,
			"reason":     "",
		})
	}
}

// ── Spend Analytics ─────────────────────────────────────────────────

type AccountSpend struct {
	AccountID    string  `json:"account_id"`
	TotalSent    int64   `json:"total_sent"`
	TotalReceived int64  `json:"total_received"`
	TxCount      int     `json:"tx_count"`
	AvgPerTx     float64 `json:"avg_per_tx"`
	BurnRate     float64 `json:"burn_rate_per_sec"`
	AnomalyScore float64 `json:"anomaly_score"`
}

func handleSpendAnalytics(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		s.mu.RLock()
		defer s.mu.RUnlock()

		accountSpends := make(map[string]*AccountSpend)
		for _, tx := range s.transactions {
			if tx.Kind == "Deposit" || tx.Kind == "FiatDeposit" {
				continue
			}
			if _, ok := accountSpends[tx.From]; !ok {
				accountSpends[tx.From] = &AccountSpend{AccountID: tx.From}
			}
			if _, ok := accountSpends[tx.To]; !ok {
				accountSpends[tx.To] = &AccountSpend{AccountID: tx.To}
			}
			accountSpends[tx.From].TotalSent += tx.Amount
			accountSpends[tx.To].TotalReceived += tx.Amount
			accountSpends[tx.From].TxCount++
		}

		var allAvgPerTx []float64
		var allBurnRates []float64
		var totalSent int64
		var txCount int

		for _, as := range accountSpends {
			totalSent += as.TotalSent
			txCount += as.TxCount
			if as.TxCount > 0 {
				as.AvgPerTx = float64(as.TotalSent) / float64(as.TxCount)
			}
			if as.TxCount > 0 {
				as.BurnRate = float64(as.TotalSent) / float64(as.TxCount)
			}
			allAvgPerTx = append(allAvgPerTx, as.AvgPerTx)
			allBurnRates = append(allBurnRates, as.BurnRate)
		}

		meanAvgPerTx := 0.0
		meanBurnRate := 0.0
		n := len(allAvgPerTx)
		if n > 0 {
			for _, v := range allAvgPerTx {
				meanAvgPerTx += v
			}
			meanAvgPerTx /= float64(n)
			for _, v := range allBurnRates {
				meanBurnRate += v
			}
			meanBurnRate /= float64(n)
		}

		for _, as := range accountSpends {
			if meanAvgPerTx > 0 {
				deviation := (as.AvgPerTx - meanAvgPerTx) / meanAvgPerTx
				if deviation < 0 {
					deviation = -deviation
				}
				as.AnomalyScore = deviation
			}
		}

		type scoredAccount struct {
			account *AccountSpend
			score   float64
		}
		sorted := make([]scoredAccount, 0, len(accountSpends))
		for _, as := range accountSpends {
			sorted = append(sorted, scoredAccount{as, as.AnomalyScore})
		}
		for i := 0; i < len(sorted); i++ {
			for j := i + 1; j < len(sorted); j++ {
				if sorted[j].score > sorted[i].score {
					sorted[i], sorted[j] = sorted[j], sorted[i]
				}
			}
		}

		results := make([]*AccountSpend, 0, len(sorted))
		for _, sa := range sorted {
			results = append(results, sa.account)
		}

		jsonResponse(w, http.StatusOK, map[string]interface{}{
			"accounts": results,
			"summary": map[string]interface{}{
				"total_analyzed":       len(results),
				"total_sent_analyzed":  totalSent,
				"total_transactions":   txCount,
				"mean_burn_rate":       meanBurnRate,
				"anomaly_threshold":    2.0,
				"high_anomaly_count":   countHighAnomaly(results, 2.0),
			},
		})
	}
}

func countHighAnomaly(accounts []*AccountSpend, threshold float64) int {
	count := 0
	for _, a := range accounts {
		if a.AnomalyScore > threshold {
			count++
		}
	}
	return count
}

// ── Transparency API ───────────────────────────────────────────────

func handleMandateSpendHistory(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		mandateID := r.URL.Query().Get("mandate_id")
		if mandateID == "" {
			// Extract from path: /transparency/mandates/{id}/spend
			// Simple approach: just use query param
			jsonError(w, http.StatusBadRequest, "mandate_id query param required")
			return
		}
		limit, offset := parsePagination(r)
		s.mu.RLock()
		defer s.mu.RUnlock()
		mandate, ok := s.mandates[mandateID]
		if !ok {
			jsonError(w, http.StatusNotFound, "mandate not found")
			return
		}
		// Find transactions involving the mandate's agent
		var results []Transaction
		for _, tx := range s.transactions {
			if tx.From == mandate.Agent || tx.To == mandate.Agent {
				results = append(results, tx)
			}
		}
		if results == nil {
			results = []Transaction{}
		}
		total := len(results)
		data := paginateSlice(results, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

func handleAccountTransparency(s *Store) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		accountID := r.URL.Query().Get("account_id")
		if accountID == "" {
			jsonError(w, http.StatusBadRequest, "account_id query param required")
			return
		}
		limit, offset := parsePagination(r)
		s.mu.RLock()
		defer s.mu.RUnlock()
		var results []Transaction
		for _, tx := range s.transactions {
			if tx.From == accountID || tx.To == accountID {
				results = append(results, tx)
			}
		}
		if results == nil {
			results = []Transaction{}
		}
		total := len(results)
		data := paginateSlice(results, total, limit, offset)
		jsonResponse(w, http.StatusOK, PaginatedResponse{
			Data:   data,
			Total:  total,
			Limit:  limit,
			Offset: offset,
		})
	}
}

// ── Main ───────────────────────────────────────────────────────────

func main() {
	cfg := loadConfig()

	db, err := database.Connect(cfg.DatabaseURL)
	if err != nil {
		logger.Error("database connection failed", "error", err)
		os.Exit(1)
	}
	if db != nil {
		defer db.Close()
	}

	store := NewStore(cfg.APIKey)

	corsMw := corsMiddleware(cfg.CORSOrigin)
	rateMw := rateLimitMiddleware(store)
	wrap := func(h http.HandlerFunc) http.HandlerFunc {
		return withAPIKey(store, corsMw(rateMw(withRequestID(h))))
	}
	idempotent := func(h http.HandlerFunc) http.HandlerFunc {
		return wrap(withIdempotency(store, h))
	}

	// Health (no auth required - withAPIKey bypasses for /health)
	http.HandleFunc("/health", wrap(handleHealth(db)))

	// Account & mandate endpoints
	http.HandleFunc("/accounts", wrap(handleAccounts(store)))
	http.HandleFunc("/accounts/fund", wrap(handleFundAccount(store)))
	http.HandleFunc("/accounts/balance", wrap(handleGetBalance(store)))
	http.HandleFunc("/mandates", wrap(handleMandates(store)))
	http.HandleFunc("/transfers", idempotent(handleTransfer(store)))
	http.HandleFunc("/transactions", wrap(handleListTransactions(store)))

	// Settlement endpoints
	http.HandleFunc("/escrows", idempotent(handleEscrows(store)))
	http.HandleFunc("/escrows/release", idempotent(handleReleaseEscrow(store)))
	http.HandleFunc("/escrows/refund", idempotent(handleRefundEscrow(store)))
	http.HandleFunc("/streams", idempotent(handleStreams(store)))
	http.HandleFunc("/streams/checkpoint", wrap(handleCheckpointStream(store)))

	// Negotiation endpoints
	http.HandleFunc("/rfps", wrap(handleRFPs(store)))
	http.HandleFunc("/proposals", wrap(handleProposals(store)))
	http.HandleFunc("/rfps/close", wrap(handleCloseRFP(store)))
	http.HandleFunc("/proposals/accept", wrap(handleAcceptProposal(store)))
	http.HandleFunc("/proposals/reject", wrap(handleRejectProposal(store)))
	http.HandleFunc("/negotiations", wrap(handleNegotiations(store)))
	http.HandleFunc("/negotiations/conclude", wrap(handleConcludeNegotiation(store)))

	// Reputation
	http.HandleFunc("/reputation", wrap(handleGetReputation(store)))
	http.HandleFunc("/reputation/rate", wrap(handleRateProvider(store)))

	// Knowledge base (tpt-eve)
	http.HandleFunc("/facts", wrap(handleQueryFacts(store)))
	http.HandleFunc("/facts/assert", wrap(handleAssertFact(store)))

	// Fiat bridge
	http.HandleFunc("/fiat/on-ramp", idempotent(handleFiatOnRamp(store)))
	http.HandleFunc("/fiat/off-ramp", idempotent(handleFiatOffRamp(store)))
	http.HandleFunc("/fiat/transactions", wrap(handleListFiatTransactions(store)))

	// Webhooks
	http.HandleFunc("/webhooks", wrap(handleCreateWebhook(store)))
	http.HandleFunc("/webhooks/list", wrap(handleListWebhooks(store)))
	http.HandleFunc("/webhooks/delete", wrap(handleDeleteWebhook(store)))

	// Policy simulation
	http.HandleFunc("/simulate/transfer", wrap(handleSimulateTransfer(store)))

	// Transparency API (read-only, public)
	http.HandleFunc("/transparency/mandates/spend", wrap(handleMandateSpendHistory(store)))
	http.HandleFunc("/transparency/accounts/transactions", wrap(handleAccountTransparency(store)))

	// Spend analytics
	http.HandleFunc("/analytics/spend", wrap(handleSpendAnalytics(store)))

	// System
	http.HandleFunc("/stats", wrap(handleStats(store)))

	// Admin endpoints (API key management)
	http.HandleFunc("/admin/api-keys", wrap(handleAddAPIKey(store)))
	http.HandleFunc("/admin/api-keys/revoke", wrap(handleRevokeAPIKey(store)))

	// Startup log
	{
		safe := cfg
		safe.APIKey = "***"
		safe.DatabaseURL = "***"
		logger.Info("starting tpt-koinon control-plane", "config", safe)
	}
	if cfg.DatabaseURL != "" {
		logger.Info("postgres persistence is available")
	}

	// Graceful shutdown
	srv := &http.Server{Addr: ":" + cfg.Port}
	go func() {
		logger.Info("tpt-koinon control-plane listening", "port", cfg.Port)
		if err := srv.ListenAndServe(); err != nil && err != http.ErrServerClosed {
			logger.Error("server error", "error", err)
			os.Exit(1)
		}
	}()

	quit := make(chan os.Signal, 1)
	signal.Notify(quit, syscall.SIGINT, syscall.SIGTERM)
	<-quit
	logger.Info("shutting down...")

	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	if err := srv.Shutdown(ctx); err != nil {
		logger.Error("forced shutdown", "error", err)
	}
	logger.Info("server stopped")
}
