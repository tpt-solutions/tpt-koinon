use crate::provider::{BaaSProvider, ProviderConfig, ProviderError, ProviderStatus, TransactionStatus};
use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use uuid::Uuid;

/// A simulated Stripe Treasury provider implementation.
///
/// In production, this would make real HTTP calls to Stripe's API.
/// This implementation mimics the behavior for development and testing.
pub struct StripeTreasuryProvider {
    config: ProviderConfig,
    connected: AtomicBool,
    balance: AtomicU64,
    simulated_latency_ms: u64,
    /// Track transaction reference -> simulated status for testing.
    tx_statuses: Mutex<std::collections::HashMap<String, TransactionStatus>>,
    /// If set, check_transaction_status returns this status for all lookups.
    forced_tx_status: Mutex<Option<TransactionStatus>>,
}

impl StripeTreasuryProvider {
    /// Create a new Stripe Treasury provider.
    pub fn new(config: ProviderConfig) -> Self {
        Self {
            config,
            connected: AtomicBool::new(false),
            balance: AtomicU64::new(0),
            simulated_latency_ms: 50,
            tx_statuses: Mutex::new(std::collections::HashMap::new()),
            forced_tx_status: Mutex::new(None),
        }
    }

    /// Create with a custom simulated latency.
    pub fn with_latency(config: ProviderConfig, latency_ms: u64) -> Self {
        Self {
            config,
            connected: AtomicBool::new(false),
            balance: AtomicU64::new(0),
            simulated_latency_ms: latency_ms,
            tx_statuses: Mutex::new(std::collections::HashMap::new()),
            forced_tx_status: Mutex::new(None),
        }
    }

    /// Force all subsequent check_transaction_status calls to return a specific status.
    /// Useful for testing failure/reversal paths.
    pub fn set_forced_tx_status(&self, status: Option<TransactionStatus>) {
        let mut fts = self.forced_tx_status.lock().unwrap();
        *fts = status;
    }

    /// Simulate a completed transaction (mark a reference as Completed).
    pub fn complete_transaction(&self, reference: &str) {
        let mut statuses = self.tx_statuses.lock().unwrap();
        statuses.insert(reference.to_string(), TransactionStatus::Completed);
    }

    /// Simulate a failed transaction.
    pub fn fail_transaction(&self, reference: &str) {
        let mut statuses = self.tx_statuses.lock().unwrap();
        statuses.insert(reference.to_string(), TransactionStatus::Failed("simulated failure".into()));
    }

    /// Simulate a reversed transaction.
    pub fn reverse_transaction(&self, reference: &str) {
        let mut statuses = self.tx_statuses.lock().unwrap();
        statuses.insert(reference.to_string(), TransactionStatus::Reversed);
    }
}

#[async_trait]
impl BaaSProvider for StripeTreasuryProvider {
    fn name(&self) -> &str {
        &self.config.name
    }

    fn status(&self) -> ProviderStatus {
        if self.connected.load(Ordering::Relaxed) {
            ProviderStatus::Connected
        } else {
            ProviderStatus::Disconnected
        }
    }

    async fn health_check(&self) -> Result<(), ProviderError> {
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        if self.config.api_key.is_empty() {
            return Err(ProviderError::AuthError("empty API key".into()));
        }
        if self.config.api_base_url.is_empty() {
            return Err(ProviderError::NetworkError("empty API base URL".into()));
        }
        self.connected.store(true, Ordering::Relaxed);
        Ok(())
    }

    async fn initiate_deposit(
        &self,
        amount_nano: u64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        if amount_nano == 0 {
            return Err(ProviderError::AmountOutOfRange { min: 1.0, max: 1e12 });
        }
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        self.balance.fetch_add(amount_nano, Ordering::Relaxed);
        Ok(format!("stripe_dep_{}_{}", &Uuid::new_v4().to_string()[..8], reference))
    }

    async fn initiate_withdrawal(
        &self,
        amount_nano: u64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        if amount_nano == 0 {
            return Err(ProviderError::AmountOutOfRange { min: 1.0, max: 1e12 });
        }
        let current = self.balance.load(Ordering::Relaxed);
        if amount_nano > current {
            return Err(ProviderError::ApiError {
                status: 402,
                message: "insufficient fiat balance".into(),
            });
        }
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        self.balance.fetch_sub(amount_nano, Ordering::Relaxed);
        Ok(format!("stripe_wd_{}_{}", &Uuid::new_v4().to_string()[..8], reference))
    }

    async fn check_transaction_status(
        &self,
        provider_reference: &str,
    ) -> Result<TransactionStatus, ProviderError> {
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        // Check forced status first
        let forced = self.forced_tx_status.lock().unwrap();
        if let Some(ref status) = *forced {
            return Ok(status.clone());
        }
        drop(forced);

        // Check per-reference status
        let statuses = self.tx_statuses.lock().unwrap();
        Ok(statuses.get(provider_reference).cloned().unwrap_or(TransactionStatus::Completed))
    }

    async fn get_fiat_balance_nano(&self, currency: &str) -> Result<u64, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        Ok(self.balance.load(Ordering::Relaxed))
    }
}
