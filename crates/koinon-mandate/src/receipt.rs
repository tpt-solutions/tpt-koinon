use chrono::{DateTime, Utc};
use koinon_core::crypto::verify_signature;
use koinon_core::koin::Koin;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A signed, verifiable mandate receipt that an agent can present to a
/// third party as proof of authorization, without requiring a callback
/// into the tpt-koinon network.
///
/// The receipt contains the essential mandate parameters and is signed
/// by the principal's private key. Anyone with the principal's public key
/// can independently verify the receipt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MandateReceipt {
    /// The mandate ID this receipt represents.
    pub mandate_id: Uuid,
    /// The principal (human) who issued the mandate.
    pub principal_id: Uuid,
    /// The agent authorized by this mandate.
    pub agent_id: Uuid,
    /// Maximum spend authorized.
    pub max_spend: Koin,
    /// Remaining budget at time of receipt issuance.
    pub remaining_budget: Koin,
    /// Categories the agent is authorized for (empty = all).
    pub allowed_categories: Vec<String>,
    /// When this receipt was issued.
    pub issued_at: DateTime<Utc>,
    /// When the mandate expires (None = never).
    pub expires_at: Option<DateTime<Utc>>,
    /// Principal's signature over the receipt fields.
    pub signature: Vec<u8>,
}

impl MandateReceipt {
    /// Create a new mandate receipt and sign it with the principal's key.
    pub fn new(
        mandate_id: Uuid,
        principal_id: Uuid,
        agent_id: Uuid,
        max_spend: Koin,
        remaining_budget: Koin,
        allowed_categories: Vec<String>,
        expires_at: Option<DateTime<Utc>>,
        signing_key: &koinon_core::crypto::KeyPair,
    ) -> Self {
        let now = Utc::now();
        let receipt = Self {
            mandate_id,
            principal_id,
            agent_id,
            max_spend,
            remaining_budget,
            allowed_categories,
            issued_at: now,
            expires_at,
            signature: Vec::new(),
        };
        let data = receipt.signing_data();
        let signature = signing_key.sign(data.as_bytes());
        Self { signature, ..receipt }
    }

    /// The canonical string to sign (all fields deterministically).
    fn signing_data(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}:{:?}:{}",
            self.mandate_id,
            self.principal_id,
            self.agent_id,
            self.max_spend.raw(),
            self.remaining_budget.raw(),
            self.allowed_categories.join(","),
            self.expires_at,
            self.issued_at.timestamp_nanos_opt().unwrap_or(0),
        )
    }

    /// Verify the receipt's signature against a principal's public key.
    pub fn verify(&self, public_key: &[u8]) -> Result<(), ReceiptError> {
        let data = self.signing_data();
        verify_signature(public_key, data.as_bytes(), &self.signature)
            .map_err(|_| ReceiptError::InvalidSignature)
    }

    /// Check whether the receipt is still valid (not expired and has budget).
    pub fn is_valid(&self) -> bool {
        if let Some(exp) = self.expires_at {
            if Utc::now() > exp {
                return false;
            }
        }
        !self.remaining_budget.is_zero()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptError {
    InvalidSignature,
}

impl std::fmt::Display for ReceiptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSignature => write!(f, "mandate receipt signature is invalid"),
        }
    }
}

impl std::error::Error for ReceiptError {}

#[cfg(test)]
mod tests {
    use super::*;
    use koinon_core::crypto::KeyPair;
    use koinon_core::koin::Koin;

    #[test]
    fn create_and_verify_receipt() {
        let principal = KeyPair::generate();
        let agent_id = Uuid::new_v4();
        let mandate_id = Uuid::new_v4();
        let max_spend = Koin::from_decimal("100.00").unwrap();

        let receipt = MandateReceipt::new(
            mandate_id,
            Uuid::new_v4(),
            agent_id,
            max_spend,
            Koin::from_decimal("75.00").unwrap(),
            vec!["compute".into()],
            None,
            &principal,
        );

        assert!(receipt.verify(&principal.verifying_key.to_bytes()).is_ok());
        assert!(receipt.is_valid());
    }

    #[test]
    fn verify_fails_with_wrong_key() {
        let principal = KeyPair::generate();
        let wrong_key = KeyPair::generate();

        let receipt = MandateReceipt::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Koin::from_decimal("50.00").unwrap(),
            Koin::from_decimal("50.00").unwrap(),
            vec![],
            None,
            &principal,
        );

        assert!(receipt.verify(&wrong_key.verifying_key.to_bytes()).is_err());
    }

    #[test]
    fn expired_receipt_is_invalid() {
        let past = Utc::now() - chrono::Duration::hours(1);

        let receipt = MandateReceipt {
            mandate_id: Uuid::new_v4(),
            principal_id: Uuid::new_v4(),
            agent_id: Uuid::new_v4(),
            max_spend: Koin::from_decimal("100.00").unwrap(),
            remaining_budget: Koin::from_decimal("50.00").unwrap(),
            allowed_categories: vec![],
            issued_at: past,
            expires_at: Some(past),
            signature: vec![],
        };

        assert!(!receipt.is_valid());
    }
}
