use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request for Proposal — an agent broadcasts a need, providers respond.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rfp {
    pub id: Uuid,
    pub requester_id: Uuid,
    pub description: String,
    pub category: String,
    pub max_budget: Koin,
    pub deadline: DateTime<Utc>,
    pub status: RfpStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RfpStatus {
    Open,
    Closed,
    Awarded,
    Expired,
}

impl Rfp {
    pub fn new(
        requester_id: Uuid,
        description: String,
        category: String,
        max_budget: Koin,
        deadline: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            requester_id,
            description,
            category,
            max_budget,
            deadline,
            status: RfpStatus::Open,
            created_at: Utc::now(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.status == RfpStatus::Open && Utc::now() < self.deadline
    }

    pub fn close(&mut self) {
        if self.status == RfpStatus::Open {
            self.status = RfpStatus::Closed;
        }
    }

    pub fn award(&mut self) {
        if self.status == RfpStatus::Closed {
            self.status = RfpStatus::Awarded;
        }
    }
}

/// A proposal from a service provider in response to an RFP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proposal {
    pub id: Uuid,
    pub rfp_id: Uuid,
    pub provider_id: Uuid,
    pub price: Koin,
    pub description: String,
    pub status: ProposalStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProposalStatus {
    Submitted,
    Accepted,
    Rejected,
    Withdrawn,
}

impl Proposal {
    pub fn new(
        rfp_id: Uuid,
        provider_id: Uuid,
        price: Koin,
        description: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            rfp_id,
            provider_id,
            price,
            description,
            status: ProposalStatus::Submitted,
            created_at: Utc::now(),
        }
    }

    pub fn accept(&mut self) {
        self.status = ProposalStatus::Accepted;
    }

    pub fn reject(&mut self) {
        self.status = ProposalStatus::Rejected;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RfpError {
    #[error("RFP is not open")]
    RfpNotOpen,
    #[error("negotiation has already concluded")]
    NegotiationConcluded,
    #[error("proposal not found")]
    ProposalNotFound,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn rfp_lifecycle() {
        let mut rfp = Rfp::new(
            Uuid::new_v4(),
            "Need LLM inference".into(),
            "compute".into(),
            koin("10.00"),
            Utc::now() + chrono::Duration::hours(24),
        );
        assert!(rfp.is_open());

        rfp.close();
        assert!(!rfp.is_open());
        assert_eq!(rfp.status, RfpStatus::Closed);

        rfp.award();
        assert_eq!(rfp.status, RfpStatus::Awarded);
    }

    #[test]
    fn proposal_submit_and_accept() {
        let rfp_id = Uuid::new_v4();
        let mut proposal = Proposal::new(
            rfp_id,
            Uuid::new_v4(),
            koin("8.50"),
            "I can provide 1M tokens".into(),
        );
        assert_eq!(proposal.status, ProposalStatus::Submitted);

        proposal.accept();
        assert_eq!(proposal.status, ProposalStatus::Accepted);
    }
}
