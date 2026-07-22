use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::koin::Koin;

pub type MandateId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MandateStatus {
    Active,
    Suspended,
    Revoked,
    Expired,
}

/// A mandate is a human-signed delegation of spending authority to an agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mandate {
    pub id: MandateId,
    pub principal_id: Uuid,
    pub agent_id: Uuid,
    pub max_spend: Koin,
    pub spent: Koin,
    pub allowed_categories: Vec<String>,
    pub status: MandateStatus,
    pub issued_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub signature: Vec<u8>,
}

impl Mandate {
    pub fn new(
        principal_id: Uuid,
        agent_id: Uuid,
        max_spend: Koin,
        allowed_categories: Vec<String>,
        expires_at: Option<DateTime<Utc>>,
        signature: Vec<u8>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            principal_id,
            agent_id,
            max_spend,
            spent: Koin::ZERO,
            allowed_categories,
            status: MandateStatus::Active,
            issued_at: Utc::now(),
            expires_at,
            signature,
        }
    }

    pub fn remaining_budget(&self) -> Koin {
        self.max_spend - self.spent
    }

    pub fn is_valid(&self) -> bool {
        if self.status != MandateStatus::Active {
            return false;
        }
        if let Some(expires) = self.expires_at {
            if Utc::now() > expires {
                return false;
            }
        }
        true
    }

    pub fn authorize(&mut self, amount: Koin) -> Result<(), MandateError> {
        if !self.is_valid() {
            return Err(MandateError::InvalidMandate);
        }
        if !self.allowed_categories.is_empty() {
            return Err(MandateError::CategoryMismatch);
        }
        let remaining = self.remaining_budget();
        if amount > remaining {
            return Err(MandateError::InsufficientBudget {
                requested: amount,
                available: remaining,
            });
        }
        self.spent += amount;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MandateError {
    #[error("mandate is not active or has expired")]
    InvalidMandate,
    #[error("transaction category not allowed by mandate")]
    CategoryMismatch,
    #[error("insufficient budget: requested {requested}, available {available}")]
    InsufficientBudget { requested: Koin, available: Koin },
}
