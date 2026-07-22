use koinon_core::koin::Koin;
use koinon_core::mandate::Mandate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// An account represents a principal's or agent's balance within the ledger.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub balance: Koin,
    pub mandates: Vec<Mandate>,
}

impl Account {
    pub fn new(owner_id: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            owner_id,
            balance: Koin::ZERO,
            mandates: Vec::new(),
        }
    }

    pub fn issue_mandate(
        &mut self,
        agent_id: Uuid,
        max_spend: Koin,
        categories: Vec<String>,
        expires_at: Option<chrono::DateTime<chrono::Utc>>,
    ) -> Mandate {
        let mandate = Mandate::new(
            self.id,
            agent_id,
            max_spend,
            categories,
            expires_at,
            vec![], // signature placeholder — real impl uses tpt-warden
        );
        self.mandates.push(mandate.clone());
        mandate
    }

    pub fn active_mandates(&self) -> Vec<&Mandate> {
        self.mandates.iter().filter(|m| m.is_valid()).collect()
    }
}
