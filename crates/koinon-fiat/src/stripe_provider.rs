use crate::provider::{BaaSProvider, ProviderConfig, ProviderError, ProviderStatus, TransactionStatus};
use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
}

impl StripeTreasuryProvider {
    /// Create a new Stripe Treasury provider.
    pub fn new(config: ProviderConfig) -> Self {
        let connected = AtomicBool::new(false);
        let balance = AtomicU64::new(0);
        Self {
            config,
            connected,
            balance,
            simulated_latency_ms: 50,
        }
    }

    /// Create with a custom simulated latency.
    pub fn with_latency(config: ProviderConfig, latency_ms: u64) -> Self {
        let connected = AtomicBool::new(false);
        let balance = AtomicU64::new(0);
        Self {
            config,
            connected,
            balance,
            simulated_latency_ms: latency_ms,
        }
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
        amount: f64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        if amount <= 0.0 {
            return Err(ProviderError::AmountOutOfRange { min: 0.01, max: 999999.99 });
        }
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        self.balance.fetch_add(amount as u64, Ordering::Relaxed);
        Ok(format!("stripe_dep_{}_{}", &Uuid::new_v4().to_string()[..8], reference))
    }

    async fn initiate_withdrawal(
        &self,
        amount: f64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        if amount <= 0.0 {
            return Err(ProviderError::AmountOutOfRange { min: 0.01, max: 999999.99 });
        }
        let current = self.balance.load(Ordering::Relaxed);
        if amount as u64 > current {
            return Err(ProviderError::ApiError {
                status: 402,
                message: "insufficient fiat balance".into(),
            });
        }
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        self.balance.fetch_sub(amount as u64, Ordering::Relaxed);
        Ok(format!("stripe_wd_{}_{}", &Uuid::new_v4().to_string()[..8], reference))
    }

    async fn check_transaction_status(
        &self,
        _provider_reference: &str,
    ) -> Result<TransactionStatus, ProviderError> {
        if self.simulated_latency_ms > 0 {
            tokio::time::sleep(tokio::time::Duration::from_millis(self.simulated_latency_ms)).await;
        }
        Ok(TransactionStatus::Completed)
    }

    async fn get_fiat_balance(&self, currency: &str) -> Result<f64, ProviderError> {
        if !self.config.supported_currencies.iter().any(|c| c == currency) {
            return Err(ProviderError::UnsupportedCurrency(currency.into()));
        }
        Ok(self.balance.load(Ordering::Relaxed) as f64)
    }
}
