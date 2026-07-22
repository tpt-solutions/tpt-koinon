use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Tracks service provider reputation via completed transaction outcomes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReputationStore {
    /// provider_id -> list of ratings (1-5 scale)
    ratings: HashMap<Uuid, Vec<u32>>,
    /// provider_id -> total completed jobs
    completed_jobs: HashMap<Uuid, u64>,
    /// provider_id -> total disputes/failed jobs
    disputes: HashMap<Uuid, u64>,
}

impl ReputationStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a successful transaction (rating 1-5).
    pub fn record_success(&mut self, provider_id: Uuid, rating: u32) {
        let rating = rating.clamp(1, 5);
        self.ratings.entry(provider_id).or_default().push(rating);
        *self.completed_jobs.entry(provider_id).or_default() += 1;
    }

    /// Record a dispute or failed transaction.
    pub fn record_dispute(&mut self, provider_id: Uuid) {
        *self.disputes.entry(provider_id).or_default() += 1;
    }

    /// Average rating for a provider (0.0 if no ratings).
    pub fn average_rating(&self, provider_id: &Uuid) -> f64 {
        match self.ratings.get(provider_id) {
            Some(ratings) if !ratings.is_empty() => {
                let sum: u32 = ratings.iter().sum();
                sum as f64 / ratings.len() as f64
            }
            _ => 0.0,
        }
    }

    /// Trust score: weighted combination of average rating and completion rate.
    /// Returns 0.0 to 5.0.
    pub fn trust_score(&self, provider_id: &Uuid) -> f64 {
        let completed = self.completed_jobs.get(provider_id).copied().unwrap_or(0);
        let disputes = self.disputes.get(provider_id).copied().unwrap_or(0);
        let total = completed + disputes;
        if total == 0 {
            return 0.0;
        }

        let avg = self.average_rating(provider_id);
        let completion_rate = completed as f64 / total as f64;

        // 70% weight on rating, 30% on completion rate (scaled to 5.0)
        avg * 0.7 + completion_rate * 5.0 * 0.3
    }

    /// Number of completed jobs.
    pub fn completed_count(&self, provider_id: &Uuid) -> u64 {
        self.completed_jobs.get(provider_id).copied().unwrap_or(0)
    }

    /// Number of disputes.
    pub fn dispute_count(&self, provider_id: &Uuid) -> u64 {
        self.disputes.get(provider_id).copied().unwrap_or(0)
    }

    /// Rank providers by trust score (highest first).
    pub fn ranked_providers(&self) -> Vec<(Uuid, f64)> {
        let mut scores: Vec<(Uuid, f64)> = self
            .completed_jobs
            .keys()
            .map(|&id| (id, self.trust_score(&id)))
            .collect();
        scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        scores
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trust_score_with_ratings() {
        let mut store = ReputationStore::new();
        let provider = Uuid::new_v4();

        // 5 successful jobs, all 5-star
        for _ in 0..5 {
            store.record_success(provider, 5);
        }

        let score = store.trust_score(&provider);
        assert!(score > 4.0, "expected > 4.0, got {}", score);
        assert_eq!(store.completed_count(&provider), 5);
    }

    #[test]
    fn disputes_lower_trust() {
        let mut store = ReputationStore::new();
        let good = Uuid::new_v4();
        let bad = Uuid::new_v4();

        for _ in 0..10 {
            store.record_success(good, 5);
        }
        for _ in 0..5 {
            store.record_success(bad, 5);
        }
        for _ in 0..5 {
            store.record_dispute(bad);
        }

        assert!(store.trust_score(&good) > store.trust_score(&bad));
    }

    #[test]
    fn ranking() {
        let mut store = ReputationStore::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();

        for _ in 0..3 {
            store.record_success(a, 4);
        }
        for _ in 0..10 {
            store.record_success(b, 5);
        }

        let ranked = store.ranked_providers();
        assert_eq!(ranked[0].0, b);
        assert_eq!(ranked[1].0, a);
    }
}
