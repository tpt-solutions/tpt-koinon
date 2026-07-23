use std::collections::HashMap;
use tpt_eve_core::{Fact, Pattern, PatternTerm, Value};
use uuid::Uuid;

/// Knowledge base for agent capabilities and service offerings.
///
/// Uses tpt-eve-core Fact triples (subject-predicate-object) to represent
/// agent capabilities, service offerings, and discovery state. Enables
/// semantic querying over the negotiation domain.
#[derive(Debug, Clone, Default)]
pub struct AgentKnowledge {
    /// All facts in working memory.
    facts: Vec<Fact>,
    /// Index: agent_id -> list of fact indices for fast lookup.
    agent_index: HashMap<Uuid, Vec<usize>>,
}

impl AgentKnowledge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Assert that an agent has a given capability.
    /// Creates fact: (agent_id, "has_capability", capability_name)
    pub fn assert_capability(&mut self, agent_id: Uuid, capability: &str) {
        let fact = Fact::asserted(
            Value::Symbol(agent_id.to_string()),
            Value::Symbol("has_capability".into()),
            Value::Symbol(capability.into()),
        );
        self.add_fact(fact);
    }

    /// Assert that an agent offers a service at a given price tier.
    /// Creates fact: (agent_id, "offers_service", service_description)
    pub fn assert_service_offer(&mut self, agent_id: Uuid, service: &str) {
        let fact = Fact::asserted(
            Value::Symbol(agent_id.to_string()),
            Value::Symbol("offers_service".into()),
            Value::Text(service.into()),
        );
        self.add_fact(fact);
    }

    /// Assert an agent's reputation score.
    /// Creates fact: (agent_id, "has_trust_score", score_str)
    /// Retracts any previous trust score for this agent first.
    pub fn assert_trust_score(&mut self, agent_id: Uuid, score: f64) {
        self.retract_by_predicate(agent_id, "has_trust_score");
        let fact = Fact::asserted(
            Value::Symbol(agent_id.to_string()),
            Value::Symbol("has_trust_score".into()),
            Value::Text(format!("{score:.2}")),
        );
        self.add_fact(fact);
    }

    /// Assert that an agent is available for work.
    pub fn assert_available(&mut self, agent_id: Uuid) {
        let fact = Fact::asserted(
            Value::Symbol(agent_id.to_string()),
            Value::Symbol("status".into()),
            Value::Symbol("available".into()),
        );
        self.add_fact(fact);
    }

    /// Revoke an assertion (remove matching facts).
    pub fn retract_by_predicate(&mut self, agent_id: Uuid, predicate: &str) {
        let id_str = agent_id.to_string();
        self.facts.retain(|f| {
            !(f.subject == Value::Symbol(id_str.clone())
                && f.predicate == Value::Symbol(predicate.into()))
        });
        self.rebuild_index();
    }

    /// Query: find all agents with a given capability.
    pub fn agents_with_capability(&self, capability: &str) -> Vec<Uuid> {
        let pattern = Pattern::new(
            PatternTerm::Variable("agent".into()),
            PatternTerm::Bound(Value::Symbol("has_capability".into())),
            PatternTerm::Bound(Value::Symbol(capability.into())),
        );
        self.query_pattern(&pattern)
    }

    /// Query: find all services offered by an agent.
    pub fn services_offered_by(&self, agent_id: Uuid) -> Vec<String> {
        let pattern = Pattern::new(
            PatternTerm::Bound(Value::Symbol(agent_id.to_string())),
            PatternTerm::Bound(Value::Symbol("offers_service".into())),
            PatternTerm::Variable("service".into()),
        );
        self.query_strings(&pattern)
    }

    /// Query: find all available agents.
    pub fn available_agents(&self) -> Vec<Uuid> {
        let pattern = Pattern::new(
            PatternTerm::Variable("agent".into()),
            PatternTerm::Bound(Value::Symbol("status".into())),
            PatternTerm::Bound(Value::Symbol("available".into())),
        );
        self.query_pattern(&pattern)
    }

    /// Query: find agents matching a capability and return them sorted by trust score.
    pub fn ranked_providers_for(&self, capability: &str) -> Vec<(Uuid, f64)> {
        let agents = self.agents_with_capability(capability);
        let mut scored: Vec<(Uuid, f64)> = agents
            .into_iter()
            .filter_map(|id| self.get_trust_score(id).map(|score| (id, score)))
            .collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scored
    }

    /// Get the trust score for an agent, if recorded.
    pub fn get_trust_score(&self, agent_id: Uuid) -> Option<f64> {
        let id_str = agent_id.to_string();
        self.facts.iter().find_map(|f| {
            if f.subject == Value::Symbol(id_str.clone())
                && f.predicate == Value::Symbol("has_trust_score".into())
            {
                f.object.as_str().parse::<f64>().ok()
            } else {
                None
            }
        })
    }

    /// Total number of facts in working memory.
    pub fn fact_count(&self) -> usize {
        self.facts.len()
    }

    /// All facts (for serialization/inspection).
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    // ── Inference Engine ──────────────────────────────────────────

    /// Run forward-chaining inference to derive new facts from existing ones.
    /// Returns the number of new derived facts added.
    ///
    /// Applies three inference rules:
    /// 1. **best_provider**: for each capability, derives (capability, "best_provider", agent_id)
    ///    for the highest-trust agent with that capability.
    /// 2. **ready_agent**: derives (agent_id, "status", "ready") for agents that have at least
    ///    one capability AND a trust_score > 0.
    /// 3. **capability_count**: derives (agent_id, "capability_count", N) for each agent,
    ///    where N is the number of distinct capabilities.
    pub fn run_inference(&mut self) -> usize {
        let before = self.fact_count();
        self.infer_best_providers();
        self.infer_readiness();
        self.infer_capability_counts();
        self.fact_count() - before
    }

    /// Derive best_provider facts: for each known capability, find the
    /// highest-trust agent and assert (capability, "best_provider", agent_id).
    /// Retracts previous best_provider inferences before re-deriving.
    fn infer_best_providers(&mut self) {
        // Retract old inferred best_provider facts
        self.facts.retain(|f| {
            !(f.predicate == Value::Symbol("best_provider".into())
                && matches!(f.source, tpt_eve_core::FactSource::Inferred { .. }))
        });
        self.rebuild_index();

        let capabilities = self.all_capabilities();
        for cap in capabilities {
            let ranked = self.ranked_providers_for(&cap);
            if let Some((best_id, _score)) = ranked.first() {
                let fact = Fact {
                    subject: Value::Symbol(cap),
                    predicate: Value::Symbol("best_provider".into()),
                    object: Value::Symbol(best_id.to_string()),
                    source: tpt_eve_core::FactSource::Inferred {
                        rule_name: Some("best_provider".into()),
                    },
                    confidence: 0.9,
                };
                self.add_fact(fact);
            }
        }
    }

    /// Derive ready_agent facts: agents with capabilities AND trust > 0
    /// get status "ready" (distinct from manually asserted "available").
    /// Retracts previous inferred readiness facts before re-deriving.
    fn infer_readiness(&mut self) {
        self.facts.retain(|f| {
            !(f.predicate == Value::Symbol("status".into())
                && f.object == Value::Symbol("ready".into())
                && matches!(f.source, tpt_eve_core::FactSource::Inferred { .. }))
        });
        self.rebuild_index();

        let agent_ids = self.all_agent_ids();
        for agent_id in agent_ids {
            let has_capability = {
                let pattern = Pattern::new(
                    PatternTerm::Bound(Value::Symbol(agent_id.to_string())),
                    PatternTerm::Bound(Value::Symbol("has_capability".into())),
                    PatternTerm::Variable("cap".into()),
                );
                self.facts.iter().any(|f| self.matches(f, &pattern))
            };
            let trust = self.get_trust_score(agent_id).unwrap_or(0.0);
            if has_capability && trust > 0.0 {
                let fact = Fact {
                    subject: Value::Symbol(agent_id.to_string()),
                    predicate: Value::Symbol("status".into()),
                    object: Value::Symbol("ready".into()),
                    source: tpt_eve_core::FactSource::Inferred {
                        rule_name: Some("ready_agent".into()),
                    },
                    confidence: 0.85,
                };
                self.add_fact(fact);
            }
        }
    }

    /// Derive capability_count facts: (agent_id, "capability_count", "N")
    /// for each agent, counting distinct capabilities.
    /// Retracts previous inferred counts before re-deriving.
    fn infer_capability_counts(&mut self) {
        self.facts.retain(|f| {
            !(f.predicate == Value::Symbol("capability_count".into())
                && matches!(f.source, tpt_eve_core::FactSource::Inferred { .. }))
        });
        self.rebuild_index();

        let agent_ids = self.all_agent_ids();
        for agent_id in agent_ids {
            let count = {
                let pattern = Pattern::new(
                    PatternTerm::Bound(Value::Symbol(agent_id.to_string())),
                    PatternTerm::Bound(Value::Symbol("has_capability".into())),
                    PatternTerm::Variable("cap".into()),
                );
                self.facts
                    .iter()
                    .filter(|f| self.matches(f, &pattern))
                    .count()
            };
            if count > 0 {
                let fact = Fact {
                    subject: Value::Symbol(agent_id.to_string()),
                    predicate: Value::Symbol("capability_count".into()),
                    object: Value::Symbol(count.to_string()),
                    source: tpt_eve_core::FactSource::Inferred {
                        rule_name: Some("capability_count".into()),
                    },
                    confidence: 1.0,
                };
                self.add_fact(fact);
            }
        }
    }

    /// Find the best provider for a capability (highest trust score).
    /// Returns (agent_id, trust_score) or None.
    pub fn best_provider_for(&self, capability: &str) -> Option<(Uuid, f64)> {
        let pattern = Pattern::new(
            PatternTerm::Bound(Value::Symbol(capability.into())),
            PatternTerm::Bound(Value::Symbol("best_provider".into())),
            PatternTerm::Variable("agent".into()),
        );
        for fact in &self.facts {
            if self.matches(fact, &pattern) {
                if let Value::Symbol(id_str) = &fact.object {
                    if let Ok(id) = id_str.parse::<Uuid>() {
                        let score = self.get_trust_score(id).unwrap_or(0.0);
                        return Some((id, score));
                    }
                }
            }
        }
        None
    }

    /// Count how many capabilities an agent has (derived fact or computed).
    pub fn capability_count(&self, agent_id: Uuid) -> usize {
        let pattern = Pattern::new(
            PatternTerm::Bound(Value::Symbol(agent_id.to_string())),
            PatternTerm::Bound(Value::Symbol("has_capability".into())),
            PatternTerm::Variable("cap".into()),
        );
        self.facts
            .iter()
            .filter(|f| self.matches(f, &pattern))
            .count()
    }

    /// Get all distinct capabilities known in the knowledge base.
    fn all_capabilities(&self) -> Vec<String> {
        let mut caps = Vec::new();
        let pattern = Pattern::new(
            PatternTerm::Variable("agent".into()),
            PatternTerm::Bound(Value::Symbol("has_capability".into())),
            PatternTerm::Variable("cap".into()),
        );
        for fact in &self.facts {
            if self.matches(fact, &pattern) {
                let cap = fact.object.as_str().to_string();
                if !caps.contains(&cap) {
                    caps.push(cap);
                }
            }
        }
        caps
    }

    /// Get all distinct agent IDs referenced in the knowledge base.
    fn all_agent_ids(&self) -> Vec<Uuid> {
        self.agent_index.keys().copied().collect()
    }

    fn add_fact(&mut self, fact: Fact) {
        let idx = self.facts.len();
        // Extract agent_id from subject if it's a UUID symbol
        if let Value::Symbol(id_str) = &fact.subject {
            if let Ok(id) = id_str.parse::<Uuid>() {
                self.agent_index.entry(id).or_default().push(idx);
            }
        }
        self.facts.push(fact);
    }

    fn rebuild_index(&mut self) {
        self.agent_index.clear();
        for (idx, fact) in self.facts.iter().enumerate() {
            if let Value::Symbol(id_str) = &fact.subject {
                if let Ok(id) = id_str.parse::<Uuid>() {
                    self.agent_index.entry(id).or_default().push(idx);
                }
            }
        }
    }

    fn query_pattern(&self, pattern: &Pattern) -> Vec<Uuid> {
        let mut results = Vec::new();
        for fact in &self.facts {
            if self.matches(fact, pattern) {
                if let Value::Symbol(id_str) = &fact.subject {
                    if let Ok(id) = id_str.parse::<Uuid>() {
                        results.push(id);
                    }
                }
            }
        }
        results.sort();
        results.dedup();
        results
    }

    fn query_strings(&self, pattern: &Pattern) -> Vec<String> {
        let mut results = Vec::new();
        for fact in &self.facts {
            if self.matches(fact, pattern) {
                results.push(fact.object.as_str().to_string());
            }
        }
        results
    }

    fn matches(&self, fact: &Fact, pattern: &Pattern) -> bool {
        self.term_matches(&fact.subject, &pattern.subject)
            && self.term_matches(&fact.predicate, &pattern.predicate)
            && self.term_matches(&fact.object, &pattern.object)
    }

    fn term_matches(&self, value: &Value, term: &PatternTerm) -> bool {
        match term {
            PatternTerm::Bound(v) => value == v,
            PatternTerm::Variable(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assert_and_query_capability() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();

        kb.assert_capability(agent, "llm_inference");
        kb.assert_capability(agent, "data_processing");

        let agents = kb.agents_with_capability("llm_inference");
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0], agent);

        let agents = kb.agents_with_capability("nonexistent");
        assert!(agents.is_empty());
    }

    #[test]
    fn ranked_providers_by_trust() {
        let mut kb = AgentKnowledge::new();
        let good = Uuid::new_v4();
        let mediocre = Uuid::new_v4();

        kb.assert_capability(good, "compute");
        kb.assert_capability(mediocre, "compute");
        kb.assert_trust_score(good, 4.8);
        kb.assert_trust_score(mediocre, 3.2);

        let ranked = kb.ranked_providers_for("compute");
        assert_eq!(ranked.len(), 2);
        assert_eq!(ranked[0].0, good);
        assert!(ranked[0].1 > ranked[1].1);
    }

    #[test]
    fn retract_removes_facts() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();

        kb.assert_capability(agent, "storage");
        assert_eq!(kb.fact_count(), 1);

        kb.retract_by_predicate(agent, "has_capability");
        assert_eq!(kb.fact_count(), 0);
    }

    #[test]
    fn available_agents_query() {
        let mut kb = AgentKnowledge::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();

        kb.assert_available(a);
        kb.assert_capability(b, "compute");

        let available = kb.available_agents();
        assert_eq!(available.len(), 1);
        assert_eq!(available[0], a);
    }

    #[test]
    fn services_offered_by_agent() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();

        kb.assert_service_offer(agent, "GPT-4 inference");
        kb.assert_service_offer(agent, "Image generation");

        let services = kb.services_offered_by(agent);
        assert_eq!(services.len(), 2);
        assert!(services.contains(&"GPT-4 inference".to_string()));
    }

    #[test]
    fn inference_derives_best_provider() {
        let mut kb = AgentKnowledge::new();
        let good = Uuid::new_v4();
        let bad = Uuid::new_v4();

        kb.assert_capability(good, "compute");
        kb.assert_capability(bad, "compute");
        kb.assert_trust_score(good, 4.9);
        kb.assert_trust_score(bad, 2.1);

        let derived = kb.run_inference();
        assert!(derived > 0, "should derive new facts");

        let best = kb.best_provider_for("compute");
        assert!(best.is_some());
        assert_eq!(best.unwrap().0, good);
    }

    #[test]
    fn inference_derives_readiness() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();
        let idle = Uuid::new_v4();

        kb.assert_capability(agent, "llm_inference");
        kb.assert_trust_score(agent, 4.5);
        // idle has no capabilities
        kb.assert_trust_score(idle, 5.0);

        kb.run_inference();

        // agent should be "ready" (has capability + trust > 0)
        let ready_pattern = Pattern::new(
            PatternTerm::Bound(Value::Symbol(agent.to_string())),
            PatternTerm::Bound(Value::Symbol("status".into())),
            PatternTerm::Bound(Value::Symbol("ready".into())),
        );
        let agent_ready = kb.facts().iter().any(|f| kb.matches(f, &ready_pattern));
        assert!(agent_ready, "agent with capability + trust should be ready");

        // idle should NOT be ready (no capabilities)
        let idle_pattern = Pattern::new(
            PatternTerm::Bound(Value::Symbol(idle.to_string())),
            PatternTerm::Bound(Value::Symbol("status".into())),
            PatternTerm::Bound(Value::Symbol("ready".into())),
        );
        let idle_ready = kb.facts().iter().any(|f| kb.matches(f, &idle_pattern));
        assert!(
            !idle_ready,
            "agent without capabilities should not be ready"
        );
    }

    #[test]
    fn inference_is_stable() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();

        kb.assert_capability(agent, "storage");
        kb.assert_trust_score(agent, 4.0);

        let first = kb.run_inference();
        let count_after_first = kb.fact_count();
        let _second = kb.run_inference();
        // Second run retracts inferred facts and re-derives same ones (stable state)
        assert_eq!(
            kb.fact_count(),
            count_after_first,
            "fact count should be stable"
        );
        assert!(first > 0, "first inference should derive new facts");
    }

    #[test]
    fn capability_count() {
        let mut kb = AgentKnowledge::new();
        let agent = Uuid::new_v4();

        kb.assert_capability(agent, "compute");
        kb.assert_capability(agent, "data");
        kb.assert_capability(agent, "ml");

        assert_eq!(kb.capability_count(agent), 3);
    }
}
