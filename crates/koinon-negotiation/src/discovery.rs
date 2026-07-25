use std::collections::HashMap;
use uuid::Uuid;

use tpt_keystone::vector::hnsw::{HnswConfig, HnswIndex, Metric};
use tpt_keystone::vector::vector::cosine_similarity;

/// Semantic provider discovery backed by tpt-prism's HNSW ANN index.
///
/// Agents register provider capability vectors (embeddings). Queries
/// against service descriptions are embedded into the same space and
/// matched via approximate nearest-neighbor search, then optionally
/// re-ranked by reputation score.
pub struct SemanticDiscovery {
    index: HnswIndex,
    id_map: Vec<Uuid>,
    provider_vectors: HashMap<Uuid, Vec<f32>>,
    embedding_dim: usize,
}

/// A single search result from the ANN index.
#[derive(Debug, Clone)]
pub struct DiscoveryResult {
    pub provider_id: Uuid,
    pub similarity: f32,
    pub rank: usize,
}

impl SemanticDiscovery {
    /// Create a new discovery engine. `embedding_dim` sets the fixed
    /// dimensionality for all registered vectors.
    pub fn new(embedding_dim: usize) -> Self {
        Self {
            index: HnswIndex::new(
                Metric::Cosine,
                HnswConfig {
                    m: 16,
                    m0: 32,
                    ef_construction: 100,
                    ef_search: 50,
                },
            ),
            id_map: Vec::new(),
            provider_vectors: HashMap::new(),
            embedding_dim,
        }
    }

    /// Create with custom HNSW tuning knobs.
    pub fn with_config(embedding_dim: usize, config: HnswConfig) -> Self {
        Self {
            index: HnswIndex::new(Metric::Cosine, config),
            id_map: Vec::new(),
            provider_vectors: HashMap::new(),
            embedding_dim,
        }
    }

    pub fn embedding_dim(&self) -> usize {
        self.embedding_dim
    }

    pub fn provider_count(&self) -> usize {
        self.provider_vectors.len()
    }

    /// Register a provider's capability embedding.
    ///
    /// The vector must have exactly `embedding_dim` dimensions.
    /// Re-registering the same provider replaces its vector.
    pub fn register_provider(
        &mut self,
        provider_id: Uuid,
        embedding: Vec<f32>,
    ) -> Result<(), DiscoveryError> {
        if embedding.len() != self.embedding_dim {
            return Err(DiscoveryError::DimensionMismatch {
                expected: self.embedding_dim,
                actual: embedding.len(),
            });
        }

        // Remove old entry if re-registering.
        self.provider_vectors.insert(provider_id, embedding.clone());

        // Insert into HNSW and record the mapping.
        let internal_id = self.index.insert(embedding);
        if internal_id >= self.id_map.len() {
            self.id_map.resize(internal_id + 1, Uuid::nil());
        }
        self.id_map[internal_id] = provider_id;

        Ok(())
    }

    /// Search for the `k` most similar providers to the given query vector.
    ///
    /// Returns results sorted by cosine similarity descending (highest = best match).
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<DiscoveryResult>, DiscoveryError> {
        if query.len() != self.embedding_dim {
            return Err(DiscoveryError::DimensionMismatch {
                expected: self.embedding_dim,
                actual: query.len(),
            });
        }

        let hits = self.index.search(query, k, None);

        let mut results: Vec<DiscoveryResult> = hits
            .into_iter()
            .filter_map(|(internal_id, _dist)| {
                let provider_id = *self.id_map.get(internal_id)?;
                // Compute exact cosine similarity for the result.
                let similarity = cosine_similarity(query, &self.provider_vectors[&provider_id])
                    .unwrap_or(0.0);
                Some((provider_id, similarity))
            })
            .enumerate()
            .map(|(rank, (provider_id, similarity))| DiscoveryResult {
                provider_id,
                similarity,
                rank,
            })
            .collect();

        // Sort by similarity descending.
        results.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Re-assign ranks after sort.
        for (i, r) in results.iter_mut().enumerate() {
            r.rank = i;
        }

        Ok(results)
    }

    /// Find the single best-matching provider for a query vector.
    pub fn best_match(&self, query: &[f32]) -> Result<Option<DiscoveryResult>, DiscoveryError> {
        Ok(self.search(query, 1)?.into_iter().next())
    }

    /// Simple bag-of-words text embedding: hashes each token into a
    /// fixed-dimension vector with unit normalization. This is a basic
    /// approach — a production system would use a trained embedding model.
    pub fn embed_text(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0f32; self.embedding_dim];
        for token in text.split_whitespace() {
            let lower = token.to_lowercase();
            // FNV-1a hash of the token, mapped to a dimension index.
            let hash = fnv1a(&lower);
            let dim = (hash as usize) % self.embedding_dim;
            // Use the lower bits for the sign.
            let sign = if (hash >> 32) & 1 == 0 { 1.0 } else { -1.0 };
            vec[dim] += sign;
        }
        // L2 normalize for cosine similarity to work correctly.
        let norm: f32 = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for v in &mut vec {
                *v /= norm;
            }
        }
        vec
    }

    /// Embed a text query and search for the top-k matching providers.
    pub fn search_text(
        &self,
        query_text: &str,
        k: usize,
    ) -> Result<Vec<DiscoveryResult>, DiscoveryError> {
        let embedding = self.embed_text(query_text);
        self.search(&embedding, k)
    }
}

/// FNV-1a 64-bit hash.
fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for byte in s.as_bytes() {
        h ^= *byte as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[derive(Debug, Clone)]
pub enum DiscoveryError {
    DimensionMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DimensionMismatch { expected, actual } => {
                write!(f, "vector dimension mismatch: expected {expected}, got {actual}")
            }
        }
    }
}

impl std::error::Error for DiscoveryError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_providers() -> (SemanticDiscovery, Vec<Uuid>) {
        let ids: Vec<Uuid> = (0..5).map(|_| Uuid::new_v4()).collect();
        let mut disc = SemanticDiscovery::new(8);

        // Provider A: strong in "compute" capability.
        let _ = disc.register_provider(ids[0], vec![1.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // Provider B: strong in "storage" capability.
        let _ = disc.register_provider(ids[1], vec![0.0, 0.0, 0.0, 1.0, 0.9, 0.0, 0.0, 0.0]);
        // Provider C: strong in "networking".
        let _ = disc.register_provider(ids[2], vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.7, 0.0]);
        // Provider D: compute + storage (generalist).
        let _ = disc.register_provider(ids[3], vec![0.7, 0.6, 0.0, 0.7, 0.6, 0.0, 0.0, 0.0]);
        // Provider E: strong in "compute" with slight storage.
        let _ = disc.register_provider(ids[4], vec![0.9, 0.5, 0.0, 0.3, 0.2, 0.0, 0.0, 0.0]);

        (disc, ids)
    }

    #[test]
    fn register_and_count() {
        let (disc, _) = make_providers();
        assert_eq!(disc.provider_count(), 5);
    }

    #[test]
    fn dimension_mismatch_rejected() {
        let mut disc = SemanticDiscovery::new(4);
        let result = disc.register_provider(Uuid::new_v4(), vec![1.0, 2.0]);
        assert!(result.is_err());
    }

    #[test]
    fn search_finds_closest_provider() {
        let (disc, ids) = make_providers();

        // Query for compute → should find provider A (index 0) closest.
        let query = vec![1.0, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let results = disc.search(&query, 3).unwrap();
        assert!(!results.is_empty());
        assert_eq!(results[0].provider_id, ids[0]);
    }

    #[test]
    fn best_match_returns_top_one() {
        let (disc, ids) = make_providers();

        let query = vec![0.0, 0.0, 0.0, 1.0, 0.8, 0.0, 0.0, 0.0];
        let best = disc.best_match(&query).unwrap().unwrap();
        assert_eq!(best.provider_id, ids[1]);
        assert_eq!(best.rank, 0);
    }

    #[test]
    fn text_embed_search_finds_matching_provider() {
        let mut disc = SemanticDiscovery::new(32);

        let provider = Uuid::new_v4();
        let _ = disc.register_provider(
            provider,
            disc.embed_text("high performance compute gpu rendering"),
        );

        let competitor = Uuid::new_v4();
        let _ = disc.register_provider(
            competitor,
            disc.embed_text("cold storage archive backup tape"),
        );

        let results = disc.search_text("gpu compute rendering performance", 2).unwrap();
        assert_eq!(results[0].provider_id, provider);
    }

    #[test]
    fn search_empty_index_returns_empty() {
        let disc = SemanticDiscovery::new(4);
        let results = disc.search(&[1.0, 0.0, 0.0, 0.0], 5).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn similarity_is_between_neg1_and_1() {
        let (disc, _) = make_providers();
        let query = vec![0.5, 0.5, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0];
        let results = disc.search(&query, 5).unwrap();
        for r in &results {
            assert!(r.similarity >= -1.0 && r.similarity <= 1.0);
        }
    }

    #[test]
    fn generalist_ranked_near_specialist_for_broad_query() {
        let (disc, ids) = make_providers();

        // A broad query touching both compute and storage dims.
        let query = vec![0.5, 0.4, 0.0, 0.5, 0.4, 0.0, 0.0, 0.0];
        let results = disc.search(&query, 5).unwrap();

        // The generalist (D, ids[3]) should rank highly.
        let generalist_rank = results.iter().find(|r| r.provider_id == ids[3]).unwrap().rank;
        assert!(generalist_rank <= 2, "generalist should be top-2 for broad query, got rank {generalist_rank}");
    }
}
