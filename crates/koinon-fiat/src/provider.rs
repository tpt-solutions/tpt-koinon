use serde::{Deserialize, Serialize};
use std::fmt;

/// Configuration for a Banking-as-a-Service provider integration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub name: String,
    pub api_base_url: String,
    pub api_key: String,
    pub webhook_secret: Option<String>,
    pub supported_currencies: Vec<String>,
}

/// Status of the BaaS provider connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderStatus {
    Disconnected,
    Connected,
    Error,
}

/// Trait for BaaS provider integrations (Stripe Treasury, Unit, etc.).
///
/// Implementations handle the actual fiat settlement with the external provider.
#[async_trait::async_trait]
pub trait BaaSProvider: Send + Sync {
    /// Provider name for logging and identification.
    fn name(&self) -> &str;

    /// Current connection status.
    fn status(&self) -> ProviderStatus;

    /// Verify that the provider API is reachable and credentials are valid.
    async fn health_check(&self) -> Result<(), ProviderError>;

    /// Initiate a fiat deposit (on-ramp). Returns a provider-side reference ID.
    /// `amount_nano` is in nano-Koin units (integer, never float).
    async fn initiate_deposit(
        &self,
        amount_nano: u64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError>;

    /// Initiate a fiat withdrawal (off-ramp). Returns a provider-side reference ID.
    /// `amount_nano` is in nano-Koin units (integer, never float).
    async fn initiate_withdrawal(
        &self,
        amount_nano: u64,
        currency: &str,
        reference: &str,
    ) -> Result<String, ProviderError>;

    /// Check the status of an external transaction by provider reference.
    async fn check_transaction_status(
        &self,
        provider_reference: &str,
    ) -> Result<TransactionStatus, ProviderError>;

    /// Get the fiat balance held at the provider, in nano-units (integer, never float).
    async fn get_fiat_balance_nano(&self, currency: &str) -> Result<u64, ProviderError>;
}

/// Status of a transaction at the external provider.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransactionStatus {
    Pending,
    Processing,
    Completed,
    Failed(String),
    Reversed,
}

/// Errors from BaaS provider interactions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ProviderError {
    /// Provider API returned an error.
    ApiError { status: u16, message: String },
    /// Network or connectivity error.
    NetworkError(String),
    /// Authentication failed.
    AuthError(String),
    /// Currency not supported by this provider.
    UnsupportedCurrency(String),
    /// Amount is outside provider limits.
    AmountOutOfRange { min: f64, max: f64 },
    /// Webhook signature verification failed.
    WebhookError(String),
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApiError { status, message } => write!(f, "provider API error {status}: {message}"),
            Self::NetworkError(msg) => write!(f, "provider network error: {msg}"),
            Self::AuthError(msg) => write!(f, "provider auth error: {msg}"),
            Self::UnsupportedCurrency(c) => write!(f, "unsupported currency: {c}"),
            Self::AmountOutOfRange { min, max } => write!(f, "amount out of range: {min}..{max}"),
            Self::WebhookError(msg) => write!(f, "webhook error: {msg}"),
        }
    }
}

impl std::error::Error for ProviderError {}
