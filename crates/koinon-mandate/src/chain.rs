use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use koinon_core::mandate::{Mandate, MandateId, MandateStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A delegation chain links a human principal to one or more agents through
/// nested mandates, forming a tree of spending authority.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DelegationChain {
    /// The root principal (KYC'd human).
    pub principal_id: Uuid,
    /// All mandates in this chain, ordered from root to leaf.
    pub mandates: Vec<Mandate>,
}

impl DelegationChain {
    pub fn new(principal_id: Uuid) -> Self {
        Self {
            principal_id,
            mandates: Vec::new(),
        }
    }

    /// Issue a direct mandate from the principal to an agent.
    pub fn issue_direct(
        &mut self,
        agent_id: Uuid,
        max_spend: Koin,
        categories: Vec<String>,
        expires_at: Option<DateTime<Utc>>,
        signing_key: Option<&koinon_core::crypto::KeyPair>,
    ) -> Mandate {
        let mandate_data = format!("{}:{}:{}:{:?}", self.principal_id, agent_id, max_spend.raw(), expires_at);
        let signature = match signing_key {
            Some(kp) => kp.sign(mandate_data.as_bytes()),
            None => vec![],
        };
        let mandate = Mandate::new(
            self.principal_id,
            agent_id,
            max_spend,
            categories,
            expires_at,
            signature,
        );
        self.mandates.push(mandate.clone());
        mandate
    }

    /// Delegate: an agent under an existing mandate re-delegates part of its
    /// budget to a sub-agent. The sub-mandate's budget cannot exceed the
    /// parent mandate's remaining budget.
    pub fn delegate(
        &mut self,
        parent_mandate_id: MandateId,
        sub_agent_id: Uuid,
        sub_budget: Koin,
        categories: Vec<String>,
        expires_at: Option<DateTime<Utc>>,
        signing_key: Option<&koinon_core::crypto::KeyPair>,
    ) -> Result<Mandate, ChainError> {
        let parent = self
            .mandates
            .iter_mut()
            .find(|m| m.id == parent_mandate_id)
            .ok_or(ChainError::ParentNotFound(parent_mandate_id))?;

        if !parent.is_valid() {
            return Err(ChainError::ParentNotActive(parent_mandate_id));
        }

        let remaining = parent.remaining_budget();
        if sub_budget > remaining {
            return Err(ChainError::InsufficientDelegationBudget {
                requested: sub_budget,
                available: remaining,
            });
        }

        parent.spent = parent.spent.checked_add(sub_budget).ok_or(
            ChainError::InsufficientDelegationBudget {
                requested: sub_budget,
                available: remaining,
            },
        )?;

        let mandate_data = format!("{}:{}:{}:{:?}", parent.agent_id, sub_agent_id, sub_budget.raw(), expires_at);
        let signature = match signing_key {
            Some(kp) => kp.sign(mandate_data.as_bytes()),
            None => vec![],
        };

        let sub_mandate = Mandate::new(
            parent.agent_id,
            sub_agent_id,
            sub_budget,
            categories,
            expires_at,
            signature,
        );
        self.mandates.push(sub_mandate.clone());
        Ok(sub_mandate)
    }

    /// Find the active mandate for a given agent.
    pub fn mandate_for_agent(&self, agent_id: Uuid) -> Option<&Mandate> {
        self.mandates
            .iter()
            .rev()
            .find(|m| m.agent_id == agent_id && m.is_valid())
    }

    /// Revoke all mandates for a given agent and cascade to sub-agents.
    pub fn revoke_agent(&mut self, agent_id: Uuid) {
        // Collect agent IDs to revoke: the target agent plus any sub-agents
        // that were delegated from mandates owned by this agent.
        let mut to_revoke: Vec<Uuid> = Vec::new();
        to_revoke.push(agent_id);

        // Find sub-agents delegated from this agent's mandates
        for m in &self.mandates {
            if m.principal_id == agent_id && m.is_valid() {
                to_revoke.push(m.agent_id);
            }
        }

        for m in &mut self.mandates {
            if to_revoke.contains(&m.agent_id) {
                m.status = MandateStatus::Revoked;
            }
        }
    }

    /// Total budget allocated across all active mandates.
    pub fn total_allocated(&self) -> Koin {
        self.mandates
            .iter()
            .filter(|m| m.is_valid())
            .fold(Koin::ZERO, |acc, m| {
                acc.checked_add(m.max_spend)
                    .expect("Koin overflow in total_allocated")
            })
    }

    /// Total amount spent across all mandates.
    pub fn total_spent(&self) -> Koin {
        self.mandates
            .iter()
            .fold(Koin::ZERO, |acc, m| {
                acc.checked_add(m.spent)
                    .expect("Koin overflow in total_spent")
            })
    }

    /// Sync the chain's mandate statuses from a `MandateStore`.
    /// Copies revocation and status changes from the store into the chain.
    pub fn sync_from_store(&mut self, store: &super::store::MandateStore) {
        for cm in &mut self.mandates {
            if let Some(sm) = store.get(&cm.id) {
                if cm.status != sm.status {
                    cm.status = sm.status.clone();
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChainError {
    #[error("parent mandate {0} not found")]
    ParentNotFound(MandateId),
    #[error("parent mandate {0} is not active")]
    ParentNotActive(MandateId),
    #[error("insufficient delegation budget: requested {requested}, available {available}")]
    InsufficientDelegationBudget { requested: Koin, available: Koin },
    #[error("no mandate found for agent {0}")]
    NoMandateForAgent(uuid::Uuid),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn issue_direct_mandate() {
        let principal = Uuid::new_v4();
        let agent = Uuid::new_v4();
        let mut chain = DelegationChain::new(principal);

        let m = chain.issue_direct(agent, koin("100.00"), vec![], None, None);
        assert!(m.is_valid());
        assert_eq!(m.max_spend, koin("100.00"));
        assert_eq!(m.remaining_budget(), koin("100.00"));
        assert_eq!(chain.mandate_for_agent(agent).unwrap().id, m.id);
    }

    #[test]
    fn delegate_to_sub_agent() {
        let principal = Uuid::new_v4();
        let agent = Uuid::new_v4();
        let sub = Uuid::new_v4();
        let mut chain = DelegationChain::new(principal);

        let parent = chain.issue_direct(agent, koin("50.00"), vec![], None, None);
        let sub_m = chain
            .delegate(parent.id, sub, koin("20.00"), vec![], None, None)
            .unwrap();

        assert!(sub_m.is_valid());
        assert_eq!(sub_m.max_spend, koin("20.00"));
        assert_eq!(chain.total_allocated(), koin("70.00"));
    }

    #[test]
    fn delegate_over_budget_fails() {
        let principal = Uuid::new_v4();
        let agent = Uuid::new_v4();
        let sub = Uuid::new_v4();
        let mut chain = DelegationChain::new(principal);

        let parent = chain.issue_direct(agent, koin("10.00"), vec![], None, None);
        let err = chain
            .delegate(parent.id, sub, koin("50.00"), vec![], None, None)
            .unwrap_err();
        assert!(matches!(
            err,
            ChainError::InsufficientDelegationBudget { .. }
        ));
    }

    #[test]
    fn revoke_agent() {
        let principal = Uuid::new_v4();
        let agent = Uuid::new_v4();
        let mut chain = DelegationChain::new(principal);

        chain.issue_direct(agent, koin("100.00"), vec![], None, None);
        assert!(chain.mandate_for_agent(agent).is_some());

        chain.revoke_agent(agent);
        assert!(chain.mandate_for_agent(agent).is_none());
    }
}
