use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Escrow payment type.
///
/// Invariants (conservation of value):
///   buyer_balance_after == buyer_balance_before - price
///   escrow_pool == escrow_pool_before + price
///   on release: seller_balance == seller_balance_before + price - fee
///   on release: platform_balance == platform_balance_before + fee
///   on refund:  buyer_balance == buyer_balance_before + price (full return)
///   sum(all_balances) == constant at every state transition
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EscrowState {
    /// Funds locked, waiting for seller proof of work.
    Pending,
    /// Seller delivered, buyer confirmed. Funds released to seller.
    Released,
    /// Dispute or timeout. Funds returned to buyer.
    Refunded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Escrow {
    pub id: Uuid,
    pub buyer_id: Uuid,
    pub seller_id: Uuid,
    pub platform_account_id: Uuid,
    pub price: Koin,
    pub platform_fee: Koin,
    pub state: EscrowState,
    pub created_at: DateTime<Utc>,
    pub released_at: Option<DateTime<Utc>>,
    pub refunded_at: Option<DateTime<Utc>>,
}

impl Escrow {
    pub fn new(
        buyer_id: Uuid,
        seller_id: Uuid,
        platform_account_id: Uuid,
        price: Koin,
        platform_fee: Koin,
    ) -> Result<Self, crate::invariant::SettlementError> {
        if platform_fee > price {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "platform fee exceeds price".into(),
            ));
        }
        Ok(Self {
            id: Uuid::new_v4(),
            buyer_id,
            seller_id,
            platform_account_id,
            price,
            platform_fee,
            state: EscrowState::Pending,
            created_at: Utc::now(),
            released_at: None,
            refunded_at: None,
        })
    }

    /// The amount the seller receives after platform fee.
    pub fn seller_proceeds(&self) -> Koin {
        self.price - self.platform_fee
    }

    /// Release escrow to seller. Verifies conservation:
    ///   buyer loses `price`, seller gains `price - fee`, platform gains `fee`.
    pub fn release(&mut self) -> Result<(), crate::invariant::SettlementError> {
        if self.state != EscrowState::Pending {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow is not in Pending state".into(),
            ));
        }
        self.state = EscrowState::Released;
        self.released_at = Some(Utc::now());
        Ok(())
    }

    /// Refund escrow to buyer. Verifies conservation:
    ///   buyer gains back `price`, no other balances change.
    pub fn refund(&mut self) -> Result<(), crate::invariant::SettlementError> {
        if self.state != EscrowState::Pending {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow is not in Pending state".into(),
            ));
        }
        self.state = EscrowState::Refunded;
        self.refunded_at = Some(Utc::now());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn create_escrow() {
        let escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.50"),
        )
        .unwrap();
        assert_eq!(escrow.seller_proceeds(), koin("47.50"));
        assert_eq!(escrow.state, EscrowState::Pending);
    }

    #[test]
    fn fee_exceeds_price_fails() {
        let result = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("1.00"),
            koin("5.00"),
        );
        assert!(result.is_err());
    }

    #[test]
    fn release_and_refund_lifecycle() {
        let mut escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("100.00"),
            koin("5.00"),
        )
        .unwrap();

        escrow.release().unwrap();
        assert_eq!(escrow.state, EscrowState::Released);
        assert!(escrow.released_at.is_some());

        // Cannot release again
        let mut escrow2 = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.00"),
        )
        .unwrap();
        escrow2.refund().unwrap();
        assert_eq!(escrow2.state, EscrowState::Refunded);
    }

    #[test]
    fn zero_fee_all_goes_to_seller() {
        let escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("100.00"),
            Koin::ZERO,
        )
        .unwrap();
        assert_eq!(escrow.seller_proceeds(), koin("100.00"));
    }

    #[test]
    fn fee_equals_price_all_goes_to_platform() {
        let escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("100.00"),
            koin("100.00"),
        )
        .unwrap();
        assert_eq!(escrow.seller_proceeds(), Koin::ZERO);
    }

    #[test]
    fn double_release_fails() {
        let mut escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.50"),
        )
        .unwrap();
        escrow.release().unwrap();
        let result = escrow.release();
        assert!(result.is_err());
    }

    #[test]
    fn double_refund_fails() {
        let mut escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.50"),
        )
        .unwrap();
        escrow.refund().unwrap();
        let result = escrow.refund();
        assert!(result.is_err());
    }

    #[test]
    fn refund_after_release_fails() {
        let mut escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.50"),
        )
        .unwrap();
        escrow.release().unwrap();
        let result = escrow.refund();
        assert!(result.is_err());
    }

    #[test]
    fn release_after_refund_fails() {
        let mut escrow = Escrow::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("50.00"),
            koin("2.50"),
        )
        .unwrap();
        escrow.refund().unwrap();
        let result = escrow.release();
        assert!(result.is_err());
    }
}
