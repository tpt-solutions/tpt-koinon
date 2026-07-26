use std::collections::HashMap;
use tpt_keystone::vector::vector::cosine_similarity;
use uuid::Uuid;

/// A registered provider with an embedding vector describing its capabilities.
#[derive(Debug, Clone)]
pub struct ProviderEmbedding {
    pub agent_id: Uuid,
    pub embedding: Vec<f32>,
    pub description: String,
}

/// Result of a semantic similarity search.
#[derive(Debug, Clone)]
pub struct ProviderMatch {
    pub agent_id: Uuid,
    pub similarity: f32,
    pub description: String,
}

/// In-memory vector index for semantic provider discovery.
///
/// Agents register embedding vectors describing their capabilities.
/// Queries use cosine similarity (via tpt-prism) to find the most
/// relevant providers for a given need.
#[derive(Debug, Clone, Default)]
pub struct SemanticProviderIndex {
    providers: Vec<ProviderEmbedding>,
    dim: Option<usize>,
    agent_map: HashMap<Uuid, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VectorError {
    #[error("dimension mismatch: expected {expected}, got {got}")]
    DimensionMismatch { expected: usize, got: usize },
    #[error("index is empty — no providers registered")]
    EmptyIndex,
}

impl SemanticProviderIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a provider with its embedding vector.
    /// All vectors must share the same dimension.
    pub fn register(
        &mut self,
        agent_id: Uuid,
        embedding: Vec<f32>,
        description: String,
    ) -> Result<(), VectorError> {
        if embedding.is_empty() {
            return Err(VectorError::DimensionMismatch {
                expected: 0,
                got: 0,
            });
        }
        if let Some(expected) = self.dim {
            if embedding.len() != expected {
                return Err(VectorError::DimensionMismatch {
                    expected,
                    got: embedding.len(),
                });
            }
        } else {
            self.dim = Some(embedding.len());
        }

        // Remove existing entry for this agent if re-registering
        self.remove(agent_id);

        let idx = self.providers.len();
        self.providers.push(ProviderEmbedding {
            agent_id,
            embedding,
            description,
        });
        self.agent_map.insert(agent_id, idx);
        Ok(())
    }

    /// Remove a provider from the index.
    pub fn remove(&mut self, agent_id: Uuid) {
        if let Some(idx) = self.agent_map.remove(&agent_id) {
            self.providers.swap_remove(idx);
            // Update the swapped element's index
            if idx < self.providers.len() {
                let moved_id = self.providers[idx].agent_id;
                self.agent_map.insert(moved_id, idx);
            }
        }
    }

    /// Find the top-k most similar providers to a query vector.
    /// Returns results sorted by descending similarity.
    pub fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<ProviderMatch>, VectorError> {
        if self.providers.is_empty() {
            return Err(VectorError::EmptyIndex);
        }
        if let Some(expected) = self.dim {
            if query.len() != expected {
                return Err(VectorError::DimensionMismatch {
                    expected,
                    got: query.len(),
                });
            }
        }

        let mut scores: Vec<ProviderMatch> = self
            .providers
            .iter()
            .filter_map(|p| {
                cosine_similarity(query, &p.embedding)
                    .ok()
                    .map(|sim| ProviderMatch {
                        agent_id: p.agent_id,
                        similarity: sim,
                        description: p.description.clone(),
                    })
            })
            .collect();

        scores.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        scores.truncate(top_k);
        Ok(scores)
    }

    /// Number of registered providers.
    pub fn len(&self) -> usize {
        self.providers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }

    /// Embedding dimension (None if empty).
    pub fn dim(&self) -> Option<usize> {
        self.dim
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_embedding(vals: &[f32]) -> Vec<f32> {
        vals.to_vec()
    }

    #[test]
    fn register_and_len() {
        let mut idx = SemanticProviderIndex::new();
        assert!(idx.is_empty());

        idx.register(
            Uuid::new_v4(),
            make_embedding(&[1.0, 0.0, 0.0]),
            "agent A".into(),
        )
        .unwrap();
        idx.register(
            Uuid::new_v4(),
            make_embedding(&[0.0, 1.0, 0.0]),
            "agent B".into(),
        )
        .unwrap();

        assert_eq!(idx.len(), 2);
        assert_eq!(idx.dim(), Some(3));
    }

    #[test]
    fn search_finds_closest() {
        let mut idx = SemanticProviderIndex::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();

        // a is close to query, b is orthogonal, c is close
        idx.register(a, make_embedding(&[1.0, 0.0, 0.0]), "compute".into())
            .unwrap();
        idx.register(b, make_embedding(&[0.0, 1.0, 0.0]), "storage".into())
            .unwrap();
        idx.register(c, make_embedding(&[0.9, 0.1, 0.0]), "inference".into())
            .unwrap();

        let results = idx
            .search(&make_embedding(&[1.0, 0.0, 0.0]), 3)
            .unwrap();

        assert_eq!(results.len(), 3);
        // a should be most similar (identical direction)
        assert_eq!(results[0].agent_id, a);
        assert!(results[0].similarity > 0.99);
        // c should be second
        assert_eq!(results[1].agent_id, c);
        // b should be last (orthogonal)
        assert!(results[2].similarity.abs() < 0.01);
    }

    #[test]
    fn dimension_mismatch_errors() {
        let mut idx = SemanticProviderIndex::new();
        idx.register(
            Uuid::new_v4(),
            make_embedding(&[1.0, 0.0]),
            "agent".into(),
        )
        .unwrap();

        let result = idx.search(&make_embedding(&[1.0, 0.0, 0.0]), 1);
        assert!(matches!(
            result,
            Err(VectorError::DimensionMismatch { .. })
        ));
    }

    #[test]
    fn empty_index_search_errors() {
        let idx = SemanticProviderIndex::new();
        let result = idx.search(&[1.0, 0.0], 5);
        assert!(matches!(result, Err(VectorError::EmptyIndex)));
    }

    #[test]
    fn remove_provider() {
        let mut idx = SemanticProviderIndex::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();

        idx.register(a, make_embedding(&[1.0, 0.0]), "A".into())
            .unwrap();
        idx.register(b, make_embedding(&[0.0, 1.0]), "B".into())
            .unwrap();
        assert_eq!(idx.len(), 2);

        idx.remove(a);
        assert_eq!(idx.len(), 1);

        let results = idx.search(&make_embedding(&[1.0, 0.0]), 5).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].agent_id, b);
    }

    #[test]
    fn reregister_updates_embedding() {
        let mut idx = SemanticProviderIndex::new();
        let a = Uuid::new_v4();

        idx.register(a, make_embedding(&[0.0, 1.0]), "old".into())
            .unwrap();
        idx.register(a, make_embedding(&[1.0, 0.0]), "new".into())
            .unwrap();

        assert_eq!(idx.len(), 1);
        let results = idx.search(&make_embedding(&[1.0, 0.0]), 1).unwrap();
        assert_eq!(results[0].agent_id, a);
        assert!(results[0].similarity > 0.99);
    }

    #[test]
    fn top_k_limits_results() {
        let mut idx = SemanticProviderIndex::new();
        for _ in 0..10 {
            idx.register(
                Uuid::new_v4(),
                make_embedding(&[1.0, 0.0]),
                "agent".into(),
            )
            .unwrap();
        }

        let results = idx.search(&make_embedding(&[1.0, 0.0]), 3).unwrap();
        assert_eq!(results.len(), 3);
    }
}
