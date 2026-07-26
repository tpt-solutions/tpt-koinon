pub mod discovery;
pub mod knowledge;
pub mod negotiate;
pub mod reputation;
pub mod rfp;
pub mod vector;

pub use discovery::{DiscoveryResult, DiscoveryError, SemanticDiscovery};
pub use knowledge::AgentKnowledge;
pub use negotiate::{NegotiationOutcome, NegotiationRound, Offer};
pub use reputation::ReputationStore;
pub use rfp::{Proposal, ProposalStatus, Rfp, RfpStatus};
pub use vector::{ProviderMatch, ProviderEmbedding, SemanticProviderIndex, VectorError};
