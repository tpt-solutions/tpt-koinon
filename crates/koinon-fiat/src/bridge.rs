use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use uuid::Uuid;

use crate::provider::BaaSProvider;
use crate::provider::TransactionStatus as ProviderTxStatus;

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
/// - Idempotency: duplicate references are rejected
#[derive(Debug)]
pub struct FiatBridge<P: BaaSProvider> {
    provider: P,
    currency: String,
    processed_references: Mutex<HashSet<String>>,
    /// Registry of all transactions, keyed by ID, for status lifecycle management.
    transactions: Mutex<HashMap<Uuid, FiatTransaction>>,
}

impl<P: BaaSProvider> FiatBridge<P> {
    pub fn new(provider: P, currency: String) -> Self {
        Self {
            provider,
            currency,
            processed_references: Mutex::new(HashSet::new()),
            transactions: Mutex::new(HashMap::new()),
        }
    }

    /// Refresh the status of a fiat transaction by querying the provider.
    pub async fn refresh_transaction_status(
        &self,
        tx_id: Uuid,
    ) -> Result<FiatTransactionStatus, FiatError> {
        let provider_ref = {
            let txns = self.transactions.lock().unwrap();
            let tx = txns.get(&tx_id)
                .ok_or(FiatError::TransactionNotFound(tx_id))?;
            tx.provider_reference.clone()
        };

        let provider_ref = provider_ref.ok_or_else(|| {
            FiatError::ProviderError("no provider reference for transaction".into())
        })?;

        let provider_status = self.provider
            .check_transaction_status(&provider_ref)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))?;

        let new_status = match provider_status {
            ProviderTxStatus::Completed => FiatTransactionStatus::Completed,
            ProviderTxStatus::Processing => FiatTransactionStatus::Processing,
            ProviderTxStatus::Pending => FiatTransactionStatus::Pending,
            ProviderTxStatus::Failed(_) => FiatTransactionStatus::Failed,
            ProviderTxStatus::Reversed => FiatTransactionStatus::Reversed,
        };

        let mut txns = self.transactions.lock().unwrap();
        if let Some(tx) = txns.get_mut(&tx_id) {
            tx.status = new_status;
            tx.updated_at = chrono::Utc::now();
            Ok(tx.status)
        } else {
            Err(FiatError::TransactionNotFound(tx_id))
        }
    }

    /// Get a fiat transaction by ID.
    pub fn get_transaction(&self, tx_id: Uuid) -> Option<FiatTransaction> {
        self.transactions.lock().unwrap().get(&tx_id).cloned()
    }

    /// List all fiat transactions.
    pub fn list_transactions(&self) -> Vec<FiatTransaction> {
        self.transactions.lock().unwrap().values().cloned().collect()
    }

    fn check_idempotency(&self, reference: &str) -> Result<(), FiatError> {
        let mut refs = self.processed_references.lock().unwrap();
        if refs.contains(reference) {
            return Err(FiatError::DuplicateReference(reference.to_string()));
        }
        refs.insert(reference.to_string());
        Ok(())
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
        self.check_idempotency(&reference)?;

        let provider_ref = self
            .provider
            .initiate_deposit(amount_koin, &self.currency, &reference)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))?;

        let now = Utc::now();
        let tx = FiatTransaction {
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
        };
        self.transactions.lock().unwrap().insert(tx.id, tx.clone());
        Ok(tx)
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
        self.check_idempotency(&reference)?;

        let provider_ref = self
            .provider
            .initiate_withdrawal(amount_koin, &self.currency, &reference)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))?;

        let now = Utc::now();
        let tx = FiatTransaction {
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
        };
        self.transactions.lock().unwrap().insert(tx.id, tx.clone());
        Ok(tx)
    }

    /// Check the current fiat balance at the provider in nano-units (useful for reconciliation).
    pub async fn provider_fiat_balance(&self) -> Result<u64, FiatError> {
        self.provider
            .get_fiat_balance_nano(&self.currency)
            .await
            .map_err(|e| FiatError::ProviderError(e.to_string()))
    }

    /// Verify conservation: the total Koin in the system should match
    /// total_fiat_held * exchange_rate.
    ///
    /// This is the core invariant that must hold for regulatory compliance.
    /// Uses integer arithmetic for precision.
    pub async fn verify_conservation(
        &self,
        total_koin_in_system: u64,
        exchange_rate_nano_per_fiat_unit: u64,
    ) -> Result<ConservationResult, FiatError> {
        let fiat_nano = self.provider_fiat_balance().await?;
        let expected_koin = fiat_nano.checked_mul(exchange_rate_nano_per_fiat_unit).unwrap_or(u64::MAX);
        let delta = (total_koin_in_system as i128) - (expected_koin as i128);
        let tolerance = 1000; // within 1000 nano-Koin (0.001 Koin) tolerance

        Ok(ConservationResult {
            total_koin_in_system,
            fiat_held_at_provider: fiat_nano,
            expected_koin,
            delta_koin: delta,
            is_balanced: delta.abs() <= tolerance,
        })
    }
}

/// Result of a conservation invariant check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConservationResult {
    pub total_koin_in_system: u64,
    pub fiat_held_at_provider: u64,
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
    DuplicateReference(String),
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
            Self::DuplicateReference(ref_) => write!(f, "duplicate reference: {ref_}"),
        }
    }
}

impl std::error::Error for FiatError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderStatus, TransactionStatus};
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
            amount_nano: u64,
            _currency: &str,
            _reference: &str,
        ) -> Result<String, crate::provider::ProviderError> {
            self.balance.fetch_add(amount_nano, Ordering::Relaxed);
            Ok(format!("mock-deposit-{}", Uuid::new_v4()))
        }

        async fn initiate_withdrawal(
            &self,
            amount_nano: u64,
            _currency: &str,
            _reference: &str,
        ) -> Result<String, crate::provider::ProviderError> {
            self.balance.fetch_sub(amount_nano, Ordering::Relaxed);
            Ok(format!("mock-withdrawal-{}", Uuid::new_v4()))
        }

        async fn check_transaction_status(
            &self,
            _provider_reference: &str,
        ) -> Result<TransactionStatus, crate::provider::ProviderError> {
            Ok(TransactionStatus::Completed)
        }

        async fn get_fiat_balance_nano(&self, _currency: &str) -> Result<u64, crate::provider::ProviderError> {
            Ok(self.balance.load(Ordering::Relaxed))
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
        let provider = MockProvider::new(100_000_000); // 100 Koin held (nano units)
        let bridge = FiatBridge::new(provider, "USD".into());

        let result = bridge.verify_conservation(100_000_000, 1).await.unwrap();
        assert!(result.is_balanced);
        assert!(result.delta_koin.abs() <= 1000);
    }

    #[tokio::test]
    async fn transaction_status_lifecycle() {
        let provider = MockProvider::new(500_000_000);
        let bridge = FiatBridge::new(provider, "USD".into());
        let account = Uuid::new_v4();

        let tx = bridge.on_ramp(account, 1_000_000, "lifecycle-test".into()).await.unwrap();
        assert_eq!(tx.status, FiatTransactionStatus::Pending);

        // Refresh should query provider (always returns Completed for MockProvider)
        let status = bridge.refresh_transaction_status(tx.id).await.unwrap();
        assert_eq!(status, FiatTransactionStatus::Completed);

        // Verify transaction is stored
        let stored = bridge.get_transaction(tx.id).unwrap();
        assert_eq!(stored.status, FiatTransactionStatus::Completed);
    }

    #[tokio::test]
    async fn conservation_check_unbalanced() {
        let provider = MockProvider::new(100_000_000);
        let bridge = FiatBridge::new(provider, "USD".into());

        // 200 koin in system but only 100 USD at provider -> delta of 100_000_000
        let result = bridge.verify_conservation(200_000_000, 1).await.unwrap();
        assert!(!result.is_balanced);
        assert!(result.delta_koin.abs() > 1000);
    }
}
