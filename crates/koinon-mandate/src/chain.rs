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
    ) -> Mandate {
        let mandate = Mandate::new(
            self.principal_id,
            agent_id,
            max_spend,
            categories,
            expires_at,
            vec![],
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
    ) -> Result<Mandate, ChainError> {
        let parent = self
            .mandates
            .iter()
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

        let sub_mandate = Mandate::new(
            parent.agent_id,
            sub_agent_id,
            sub_budget,
            categories,
            expires_at,
            vec![],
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

    /// Revoke all mandates for a given agent.
    pub fn revoke_agent(&mut self, agent_id: Uuid) {
        for m in &mut self.mandates {
            if m.agent_id == agent_id {
                m.status = MandateStatus::Revoked;
            }
        }
    }

    /// Total budget allocated across all active mandates.
    pub fn total_allocated(&self) -> Koin {
        self.mandates
            .iter()
            .filter(|m| m.is_valid())
            .fold(Koin::ZERO, |acc, m| acc + m.max_spend)
    }

    /// Total amount spent across all mandates.
    pub fn total_spent(&self) -> Koin {
        self.mandates
            .iter()
            .fold(Koin::ZERO, |acc, m| acc + m.spent)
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

        let m = chain.issue_direct(agent, koin("100.00"), vec![], None);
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

        let parent = chain.issue_direct(agent, koin("50.00"), vec![], None);
        let sub_m = chain
            .delegate(parent.id, sub, koin("20.00"), vec![], None)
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

        let parent = chain.issue_direct(agent, koin("10.00"), vec![], None);
        let err = chain
            .delegate(parent.id, sub, koin("50.00"), vec![], None)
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

        chain.issue_direct(agent, koin("100.00"), vec![], None);
        assert!(chain.mandate_for_agent(agent).is_some());

        chain.revoke_agent(agent);
        assert!(chain.mandate_for_agent(agent).is_none());
    }
}
