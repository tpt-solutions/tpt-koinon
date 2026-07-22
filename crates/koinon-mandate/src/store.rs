use std::collections::HashMap;
use koinon_core::mandate::{Mandate, MandateId, MandateStatus};
use koinon_core::koin::Koin;
use uuid::Uuid;

/// In-memory mandate store. Production would persist via tpt-keystone.
#[derive(Debug, Default)]
pub struct MandateStore {
    mandates: HashMap<MandateId, Mandate>,
    /// Index: agent_id -> mandate_ids
    by_agent: HashMap<Uuid, Vec<MandateId>>,
    /// Index: principal_id -> mandate_ids
    by_principal: HashMap<Uuid, Vec<MandateId>>,
}

impl MandateStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a new mandate.
    pub fn insert(&mut self, mandate: Mandate) {
        self.by_agent
            .entry(mandate.agent_id)
            .or_default()
            .push(mandate.id);
        self.by_principal
            .entry(mandate.principal_id)
            .or_default()
            .push(mandate.id);
        self.mandates.insert(mandate.id, mandate);
    }

    /// Get a mandate by ID.
    pub fn get(&self, id: &MandateId) -> Option<&Mandate> {
        self.mandates.get(id)
    }

    /// Get a mutable reference to a mandate.
    pub fn get_mut(&mut self, id: &MandateId) -> Option<&mut Mandate> {
        self.mandates.get_mut(id)
    }

    /// All active mandates for a given agent.
    pub fn active_for_agent(&self, agent_id: Uuid) -> Vec<&Mandate> {
        self.by_agent
            .get(&agent_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.mandates.get(id))
                    .filter(|m| m.is_valid())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// All mandates issued by a principal.
    pub fn for_principal(&self, principal_id: Uuid) -> Vec<&Mandate> {
        self.by_principal
            .get(&principal_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.mandates.get(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Authorize a spend against a mandate. Deducts from the mandate's budget.
    pub fn authorize_spend(
        &mut self,
        mandate_id: &MandateId,
        amount: Koin,
    ) -> Result<(), crate::chain::ChainError> {
        let mandate = self
            .mandates
            .get_mut(mandate_id)
            .ok_or(crate::chain::ChainError::ParentNotFound(*mandate_id))?;

        if !mandate.is_valid() {
            return Err(crate::chain::ChainError::ParentNotActive(*mandate_id));
        }

        let remaining = mandate.remaining_budget();
        if amount > remaining {
            return Err(crate::chain::ChainError::InsufficientDelegationBudget {
                requested: amount,
                available: remaining,
            });
        }

        mandate.spent += amount;
        Ok(())
    }

    /// Revoke a mandate.
    pub fn revoke(&mut self, mandate_id: &MandateId) -> bool {
        if let Some(m) = self.mandates.get_mut(mandate_id) {
            m.status = MandateStatus::Revoked;
            true
        } else {
            false
        }
    }

    /// Total number of mandates in the store.
    pub fn len(&self) -> usize {
        self.mandates.len()
    }

    /// Whether the store is empty.
    pub fn is_empty(&self) -> bool {
        self.mandates.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    fn dummy_mandate(agent: Uuid, budget: &str) -> Mandate {
        Mandate::new(
            Uuid::new_v4(),
            agent,
            koin(budget),
            vec![],
            None,
            vec![],
        )
    }

    #[test]
    fn insert_and_lookup() {
        let mut store = MandateStore::new();
        let agent = Uuid::new_v4();
        let m = dummy_mandate(agent, "50.00");
        let id = m.id;
        store.insert(m);

        assert_eq!(store.get(&id).unwrap().max_spend, koin("50.00"));
        assert_eq!(store.active_for_agent(agent).len(), 1);
    }

    #[test]
    fn authorize_spend_deducts() {
        let mut store = MandateStore::new();
        let agent = Uuid::new_v4();
        let m = dummy_mandate(agent, "100.00");
        let id = m.id;
        store.insert(m);

        store.authorize_spend(&id, koin("30.00")).unwrap();
        assert_eq!(store.get(&id).unwrap().remaining_budget(), koin("70.00"));
    }

    #[test]
    fn authorize_over_budget_fails() {
        let mut store = MandateStore::new();
        let agent = Uuid::new_v4();
        let m = dummy_mandate(agent, "10.00");
        let id = m.id;
        store.insert(m);

        let err = store.authorize_spend(&id, koin("50.00")).unwrap_err();
        assert!(matches!(err, crate::chain::ChainError::InsufficientDelegationBudget { .. }));
    }

    #[test]
    fn revoke_prevents_auth() {
        let mut store = MandateStore::new();
        let agent = Uuid::new_v4();
        let m = dummy_mandate(agent, "100.00");
        let id = m.id;
        store.insert(m);

        store.revoke(&id);
        let err = store.authorize_spend(&id, koin("1.00")).unwrap_err();
        assert!(matches!(err, crate::chain::ChainError::ParentNotActive(_)));
    }
}
