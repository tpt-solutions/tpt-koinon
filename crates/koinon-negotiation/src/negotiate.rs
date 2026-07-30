use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A single round of autonomous price/terms negotiation between agents.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NegotiationRound {
    pub id: Uuid,
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub service_description: String,
    pub rounds: Vec<Offer>,
    pub outcome: Option<NegotiationOutcome>,
    pub started_at: DateTime<Utc>,
    pub deadline: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub from_agent: Uuid,
    pub price: Koin,
    pub terms: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NegotiationOutcome {
    /// Both parties agreed on price and terms.
    Agreed,
    /// Deadline passed without agreement.
    TimedOut,
    /// One party walked away.
    Aborted,
}

impl NegotiationRound {
    pub fn new(
        buyer_id: Uuid,
        seller_id: Uuid,
        service_description: String,
        deadline: DateTime<Utc>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            buyer_id,
            seller_id,
            service_description,
            rounds: Vec::new(),
            outcome: None,
            started_at: Utc::now(),
            deadline,
        }
    }

    /// Submit an offer. Returns Err if negotiation is already concluded.
    pub fn offer(&mut self, offer: Offer) -> Result<(), crate::rfp::RfpError> {
        if self.outcome.is_some() {
            return Err(crate::rfp::RfpError::NegotiationConcluded);
        }
        if Utc::now() > self.deadline {
            self.outcome = Some(NegotiationOutcome::TimedOut);
            return Err(crate::rfp::RfpError::NegotiationConcluded);
        }
        if offer.from_agent != self.buyer_id && offer.from_agent != self.seller_id {
            return Err(crate::rfp::RfpError::InvalidAmount(
                "offer from_agent must be buyer or seller".into(),
            ));
        }
        if offer.price <= Koin::ZERO {
            return Err(crate::rfp::RfpError::InvalidAmount(
                "offer price must be positive".into(),
            ));
        }
        self.rounds.push(offer);
        Ok(())
    }

    /// Check if buyer and last seller offer are within tolerance.
    /// If so, the negotiation is agreed.
    pub fn try_conclude(&mut self) -> Option<NegotiationOutcome> {
        if self.outcome.is_some() {
            return self.outcome;
        }

        // Find buyer's last offer and seller's last offer
        let buyer_offer = self
            .rounds
            .iter()
            .rev()
            .find(|o| o.from_agent == self.buyer_id);
        let seller_offer = self
            .rounds
            .iter()
            .rev()
            .find(|o| o.from_agent == self.seller_id);

        if let (Some(buy), Some(sell)) = (buyer_offer, seller_offer) {
            // Agreed if within 5% of each other
            let diff = if buy.price.raw() > sell.price.raw() {
                buy.price.raw() - sell.price.raw()
            } else {
                sell.price.raw() - buy.price.raw()
            };
            let avg = (buy.price.raw() + sell.price.raw()) / 2;
            if avg > 0 && ((diff * 100 + avg / 2) / avg) <= 5 {
                self.outcome = Some(NegotiationOutcome::Agreed);
            }
        }

        self.outcome
    }

    /// Abort the negotiation.
    pub fn abort(&mut self) {
        self.outcome = Some(NegotiationOutcome::Aborted);
    }

    /// Final agreed price, if any.
    pub fn agreed_price(&self) -> Option<Koin> {
        if self.outcome != Some(NegotiationOutcome::Agreed) {
            return None;
        }
        let buyer = self
            .rounds
            .iter()
            .rev()
            .find(|o| o.from_agent == self.buyer_id)?;
        let seller = self
            .rounds
            .iter()
            .rev()
            .find(|o| o.from_agent == self.seller_id)?;
        // Average of final offers
        Some(Koin::from_raw((buyer.price.raw() + seller.price.raw()) / 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn negotiation_agreed() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "LLM inference".into(),
            Utc::now() + chrono::Duration::hours(1),
        );

        // Buyer offers 9.00
        neg.offer(Offer {
            from_agent: buyer,
            price: koin("9.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();

        // Seller counters 9.20 (within 5%)
        neg.offer(Offer {
            from_agent: seller,
            price: koin("9.20"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();

        // Seller agrees with buyer's latest
        neg.offer(Offer {
            from_agent: seller,
            price: koin("9.10"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();

        neg.offer(Offer {
            from_agent: buyer,
            price: koin("9.10"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();

        let outcome = neg.try_conclude();
        assert_eq!(outcome, Some(NegotiationOutcome::Agreed));
        assert_eq!(neg.agreed_price(), Some(koin("9.10")));
    }

    #[test]
    fn abort_prevents_offers() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "Data processing".into(),
            Utc::now() + chrono::Duration::hours(1),
        );

        neg.abort();
        let result = neg.offer(Offer {
            from_agent: buyer,
            price: koin("5.00"),
            terms: None,
            timestamp: Utc::now(),
        });
        assert!(result.is_err());
    }

    #[test]
    fn single_offer_does_not_conclude() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "Service".into(),
            Utc::now() + chrono::Duration::hours(1),
        );
        neg.offer(Offer {
            from_agent: buyer,
            price: koin("100.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();
        let outcome = neg.try_conclude();
        assert_eq!(outcome, None);
    }

    #[test]
    fn offers_far_apart_do_not_conclude() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "Service".into(),
            Utc::now() + chrono::Duration::hours(1),
        );
        // 50% apart — way outside 5% tolerance
        neg.offer(Offer {
            from_agent: buyer,
            price: koin("100.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();
        neg.offer(Offer {
            from_agent: seller,
            price: koin("150.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();
        let outcome = neg.try_conclude();
        assert_eq!(outcome, None);
    }

    #[test]
    fn agreed_price_is_average_of_final_offers() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "Service".into(),
            Utc::now() + chrono::Duration::hours(1),
        );
        neg.offer(Offer {
            from_agent: buyer,
            price: koin("100.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();
        neg.offer(Offer {
            from_agent: seller,
            price: koin("104.00"),
            terms: None,
            timestamp: Utc::now(),
        })
        .unwrap();
        // Within 5%: diff=4, avg=102, 4*100/102 = 3.9% <= 5%
        neg.try_conclude();
        assert_eq!(neg.agreed_price(), Some(koin("102.00")));
    }

    #[test]
    fn agreed_price_none_if_not_agreed() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let neg = NegotiationRound::new(
            buyer,
            seller,
            "Service".into(),
            Utc::now() + chrono::Duration::hours(1),
        );
        assert_eq!(neg.agreed_price(), None);
    }

    #[test]
    fn abort_outcome_is_aborted() {
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let mut neg = NegotiationRound::new(
            buyer,
            seller,
            "Service".into(),
            Utc::now() + chrono::Duration::hours(1),
        );
        neg.abort();
        assert_eq!(neg.outcome, Some(NegotiationOutcome::Aborted));
        // try_conclude should return Aborted, not change it
        let outcome = neg.try_conclude();
        assert_eq!(outcome, Some(NegotiationOutcome::Aborted));
    }
}
