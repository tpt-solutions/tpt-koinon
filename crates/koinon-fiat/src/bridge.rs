use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::provider::BaaSProvider;

/// Direction of a fiat bridge transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FiatTransactionKind {
    /// Fiat deposited into the system, Koin minted to account (on-ramp).
    OnRamp,
    /// Koin burned from account, fiat sent to user (off-ramp).
    OffRamp,
}

/// Lifecycle status of a fiat transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FiatTransactionStatus {
    /// Transaction initiated, awaiting provider confirmation.
    Pending,
    /// Provider is processing the transaction.
    Processing,
    /// Transaction completed successfully.
    Completed,
    /// Transaction failed at the provider level.
    Failed,
    /// Transaction was reversed (e.g., chargeback on deposit).
    Reversed,
}

/// A record of a fiat bridge transaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiatTransaction {
    pub id: Uuid,
    pub account_id: Uuid,
    pub kind: FiatTransactionKind,
    pub amount_koin: u64,
    pub currency: String,
    pub reference: String,
    pub provider_reference: Option<String>,
    pub status: FiatTransactionStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// The fiat bridge connects the internal Koin ledger to external fiat rails.
///
/// It handles:
/// - On-ramp: fiat deposit → Koin minted to user account
/// - Off-ramp: Koin burned from user account → fiat withdrawal
/// - Conservation invariant: total minted Koin == total fiat held at provider
#[derive(Debug)]
pub struct FiatBridge<P: BaaSProvider> {
    provider: P,
    currency: String,
}

impl<P: BaaSProvider> FiatBridge<P> {
    pub fn new(provider: P, currency: String) -> Self {
        Self { provider, currency }
    }

    pub fn provider_name(&self) -> &str {
        self.provider.name()
    }

    pub fn currency(&self) -> &str {
        &self.currency
    }

    /// Initiate an on-ramp: deposit fiat, mint Koin to the user's account.
    ///
    /// Returns the FiatTransaction record for tracking. The caller is responsible
    /// for actually crediting the user's account balance upon completion.
    pub async fn on_ramp(
        &self,
        account_id: Uuid,
        amount_koin: u64,
        reference: String,
    ) -> Result<FiatTransaction, FiatError> {
        if amount_koin == 0 {
            return Err(FiatError::ZeroAmount);
        }

        let provider_ref = self
            .provider
            .initiate_deposit(amount_koin as f64, &self.currency, &reference)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))?;

        let now = Utc::now();
        Ok(FiatTransaction {
            id: Uuid::new_v4(),
            account_id,
            kind: FiatTransactionKind::OnRamp,
            amount_koin,
            currency: self.currency.clone(),
            reference,
            provider_reference: Some(provider_ref),
            status: FiatTransactionStatus::Pending,
            created_at: now,
            updated_at: now,
        })
    }

    /// Initiate an off-ramp: burn Koin from the user's account, withdraw fiat.
    ///
    /// The caller must verify sufficient balance and debit the account before
    /// calling this method.
    pub async fn off_ramp(
        &self,
        account_id: Uuid,
        amount_koin: u64,
        reference: String,
    ) -> Result<FiatTransaction, FiatError> {
        if amount_koin == 0 {
            return Err(FiatError::ZeroAmount);
        }

        let provider_ref = self
            .provider
            .initiate_withdrawal(amount_koin as f64, &self.currency, &reference)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))?;

        let now = Utc::now();
        Ok(FiatTransaction {
            id: Uuid::new_v4(),
            account_id,
            kind: FiatTransactionKind::OffRamp,
            amount_koin,
            currency: self.currency.clone(),
            reference,
            provider_reference: Some(provider_ref),
            status: FiatTransactionStatus::Pending,
            created_at: now,
            updated_at: now,
        })
    }

    /// Check the current fiat balance at the provider (useful for reconciliation).
    pub async fn provider_fiat_balance(&self) -> Result<f64, FiatError> {
        self.provider
            .get_fiat_balance(&self.currency)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))
    }

    /// Verify conservation: the total Koin in the system should match
    /// total_fiat_held * exchange_rate.
    ///
    /// This is the core invariant that must hold for regulatory compliance.
    pub async fn verify_conservation(
        &self,
        total_koin_in_system: u64,
        exchange_rate_koin_per_fiat: f64,
    ) -> Result<ConservationResult, FiatError> {
        let fiat_held = self.provider_fiat_balance().await?;
        let expected_koin = (fiat_held * exchange_rate_koin_per_fiat) as u64;
        let delta = total_koin_in_system as i128 - expected_koin as i128;

        Ok(ConservationResult {
            total_koin_in_system,
            fiat_held_at_provider: fiat_held,
            expected_koin,
            delta_koin: delta,
            is_balanced: delta.abs() < 1, // within 1 nano-koin tolerance
        })
    }
}

/// Result of a conservation invariant check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConservationResult {
    pub total_koin_in_system: u64,
    pub fiat_held_at_provider: f64,
    pub expected_koin: u64,
    pub delta_koin: i128,
    pub is_balanced: bool,
}

/// Errors from fiat bridge operations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FiatError {
    ZeroAmount,
    InsufficientBalance { available: u64, requested: u64 },
    ProviderError(String),
    ConservationViolation { delta: i128 },
    TransactionNotFound(Uuid),
}

impl std::fmt::Display for FiatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroAmount => write!(f, "amount must be positive"),
            Self::InsufficientBalance { available, requested } => {
                write!(f, "insufficient balance: have {available}, need {requested}")
            }
            Self::ProviderError(msg) => write!(f, "provider error: {msg}"),
            Self::ConservationViolation { delta } => {
                write!(f, "conservation violation: delta of {delta} koin")
            }
            Self::TransactionNotFound(id) => write!(f, "transaction not found: {id}"),
        }
    }
}

impl std::error::Error for FiatError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderConfig, ProviderStatus, TransactionStatus};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    /// Mock BaaS provider for testing.
    struct MockProvider {
        connected: AtomicBool,
        balance: AtomicU64,
    }

    impl MockProvider {
        fn new(initial_balance: u64) -> Self {
            Self {
                connected: AtomicBool::new(true),
                balance: AtomicU64::new(initial_balance),
            }
        }
    }

    #[async_trait::async_trait]
    impl BaaSProvider for MockProvider {
        fn name(&self) -> &str {
            "mock-provider"
        }

        fn status(&self) -> ProviderStatus {
            if self.connected.load(Ordering::Relaxed) {
                ProviderStatus::Connected
            } else {
                ProviderStatus::Disconnected
            }
        }

        async fn health_check(&self) -> Result<(), crate::provider::ProviderError> {
            if self.connected.load(Ordering::Relaxed) {
                Ok(())
            } else {
                Err(crate::provider::ProviderError::NetworkError(
                    "disconnected".into(),
                ))
            }
        }

        async fn initiate_deposit(
            &self,
            amount: f64,
            _currency: &str,
            _reference: &str,
        ) -> Result<String, crate::provider::ProviderError> {
            self.balance.fetch_add(amount as u64, Ordering::Relaxed);
            Ok(format!("mock-deposit-{}", Uuid::new_v4()))
        }

        async fn initiate_withdrawal(
            &self,
            amount: f64,
            _currency: &str,
            _reference: &str,
        ) -> Result<String, crate::provider::ProviderError> {
            self.balance.fetch_sub(amount as u64, Ordering::Relaxed);
            Ok(format!("mock-withdrawal-{}", Uuid::new_v4()))
        }

        async fn check_transaction_status(
            &self,
            _provider_reference: &str,
        ) -> Result<TransactionStatus, crate::provider::ProviderError> {
            Ok(TransactionStatus::Completed)
        }

        async fn get_fiat_balance(&self, _currency: &str) -> Result<f64, crate::provider::ProviderError> {
            Ok(self.balance.load(Ordering::Relaxed) as f64)
        }
    }

    #[tokio::test]
    async fn on_ramp_creates_transaction() {
        let provider = MockProvider::new(0);
        let bridge = FiatBridge::new(provider, "USD".into());
        let account = Uuid::new_v4();

        let tx = bridge.on_ramp(account, 1_000_000, "test-deposit".into()).await.unwrap();

        assert_eq!(tx.kind, FiatTransactionKind::OnRamp);
        assert_eq!(tx.amount_koin, 1_000_000);
        assert_eq!(tx.status, FiatTransactionStatus::Pending);
        assert!(tx.provider_reference.is_some());
    }

    #[tokio::test]
    async fn off_ramp_creates_transaction() {
        let provider = MockProvider::new(500_000);
        let bridge = FiatBridge::new(provider, "USD".into());
        let account = Uuid::new_v4();

        let tx = bridge.off_ramp(account, 200_000, "test-withdrawal".into()).await.unwrap();

        assert_eq!(tx.kind, FiatTransactionKind::OffRamp);
        assert_eq!(tx.amount_koin, 200_000);
        assert_eq!(tx.status, FiatTransactionStatus::Pending);
    }

    #[tokio::test]
    async fn zero_amount_rejected() {
        let provider = MockProvider::new(0);
        let bridge = FiatBridge::new(provider, "USD".into());
        let account = Uuid::new_v4();

        let result = bridge.on_ramp(account, 0, "zero".into()).await;
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), FiatError::ZeroAmount));
    }

    #[tokio::test]
    async fn conservation_check_balanced() {
        let provider = MockProvider::new(100); // 100 USD held
        let bridge = FiatBridge::new(provider, "USD".into());

        let result = bridge.verify_conservation(100, 1.0).await.unwrap();
        assert!(result.is_balanced);
        assert_eq!(result.delta_koin, 0);
    }

    #[tokio::test]
    async fn conservation_check_unbalanced() {
        let provider = MockProvider::new(100);
        let bridge = FiatBridge::new(provider, "USD".into());

        // 200 koin in system but only 100 USD at provider -> delta of 100
        let result = bridge.verify_conservation(200, 1.0).await.unwrap();
        assert!(!result.is_balanced);
        assert_eq!(result.delta_koin, 100);
    }
}
