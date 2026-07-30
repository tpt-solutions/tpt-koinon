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
    ) -> Result<Self, RfpError> {
        if max_budget <= Koin::ZERO {
            return Err(RfpError::InvalidAmount("max_budget must be positive".into()));
        }
        Ok(Self {
            id: Uuid::new_v4(),
            requester_id,
            description,
            category,
            max_budget,
            deadline,
            status: RfpStatus::Open,
            created_at: Utc::now(),
        })
    }

    pub fn is_open(&self) -> bool {
        self.status == RfpStatus::Open && Utc::now() < self.deadline
    }

    pub fn close(&mut self) -> Result<(), RfpError> {
        if self.status != RfpStatus::Open {
            return Err(RfpError::InvalidState(format!(
                "cannot close RFP in {:?} state",
                self.status
            )));
        }
        self.status = RfpStatus::Closed;
        Ok(())
    }

    pub fn award(&mut self) -> Result<(), RfpError> {
        if self.status != RfpStatus::Closed {
            return Err(RfpError::InvalidState(format!(
                "cannot award RFP in {:?} state",
                self.status
            )));
        }
        self.status = RfpStatus::Awarded;
        Ok(())
    }
}

/// A proposal from a service provider in response to an RFP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proposal {
    pub id: Uuid,
    pub rfp_id: Uuid,
    pub provider_id: Uuid,
    pub price: Koin,
    pub rfp_max_budget: Option<Koin>,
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
        rfp_max_budget: Option<Koin>,
    ) -> Result<Self, RfpError> {
        if price <= Koin::ZERO {
            return Err(RfpError::InvalidAmount("proposal price must be positive".into()));
        }
        if let Some(max_budget) = rfp_max_budget {
            if price > max_budget {
                return Err(RfpError::ExceedsBudget);
            }
        }
        Ok(Self {
            id: Uuid::new_v4(),
            rfp_id,
            provider_id,
            price,
            rfp_max_budget,
            description,
            status: ProposalStatus::Submitted,
            created_at: Utc::now(),
        })
    }

    pub fn accept(&mut self) -> Result<(), RfpError> {
        if self.status != ProposalStatus::Submitted {
            return Err(RfpError::InvalidState(format!(
                "cannot accept proposal in {:?} state",
                self.status
            )));
        }
        self.status = ProposalStatus::Accepted;
        Ok(())
    }

    pub fn reject(&mut self) -> Result<(), RfpError> {
        if self.status != ProposalStatus::Submitted {
            return Err(RfpError::InvalidState(format!(
                "cannot reject proposal in {:?} state",
                self.status
            )));
        }
        self.status = ProposalStatus::Rejected;
        Ok(())
    }

    pub fn withdraw(&mut self) -> Result<(), RfpError> {
        if self.status != ProposalStatus::Submitted {
            return Err(RfpError::InvalidState(format!(
                "cannot withdraw proposal in {:?} state",
                self.status
            )));
        }
        self.status = ProposalStatus::Withdrawn;
        Ok(())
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
    #[error("invalid amount: {0}")]
    InvalidAmount(String),
    #[error("invalid state transition: {0}")]
    InvalidState(String),
    #[error("proposal price exceeds RFP max_budget")]
    ExceedsBudget,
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
        )
        .unwrap();
        assert!(rfp.is_open());

        rfp.close().unwrap();
        assert!(!rfp.is_open());
        assert_eq!(rfp.status, RfpStatus::Closed);

        rfp.award().unwrap();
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
            Some(koin("10.00")),
        )
        .unwrap();
        assert_eq!(proposal.status, ProposalStatus::Submitted);

        proposal.accept().unwrap();
        assert_eq!(proposal.status, ProposalStatus::Accepted);
    }

    #[test]
    fn proposal_exceeds_budget_fails() {
        let rfp_id = Uuid::new_v4();
        let result = Proposal::new(
            rfp_id,
            Uuid::new_v4(),
            koin("15.00"),
            "Over budget".into(),
            Some(koin("10.00")),
        );
        assert!(matches!(result, Err(RfpError::ExceedsBudget)));
    }

    #[test]
    fn proposal_no_budget_check_passes() {
        let rfp_id = Uuid::new_v4();
        let result = Proposal::new(
            rfp_id,
            Uuid::new_v4(),
            koin("15.00"),
            "No budget limit".into(),
            None,
        );
        assert!(result.is_ok());
    }
}
