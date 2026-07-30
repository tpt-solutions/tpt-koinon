use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::Ledger;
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
    /// Transaction ID(s) for the EscrowLock step that moved funds into escrow.
    pub lock_tx_ids: Vec<Uuid>,
    /// Whether funds have been locked via an EscrowLock transaction.
    pub locked: bool,
}

impl Escrow {
    pub fn new(
        buyer_id: Uuid,
        seller_id: Uuid,
        platform_account_id: Uuid,
        price: Koin,
        platform_fee: Koin,
    ) -> Result<Self, crate::invariant::SettlementError> {
        if price <= Koin::ZERO {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "price must be positive".into(),
            ));
        }
        if platform_fee.is_negative() {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "platform fee must not be negative".into(),
            ));
        }
        if platform_fee > price {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "platform fee exceeds price".into(),
            ));
        }
        if buyer_id == seller_id {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "buyer and seller must differ".into(),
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
            lock_tx_ids: Vec::new(),
            locked: false,
        })
    }

    /// The amount the seller receives after platform fee.
    pub fn seller_proceeds(&self) -> Koin {
        self.price.checked_sub(self.platform_fee).unwrap_or(Koin::ZERO)
    }

    /// Lock the escrow: atomically move the buyer's funds to the platform account.
    /// Uses TransactionKind::EscrowLock to distinguish from regular transfers.
    /// Returns the transaction ID of the lock transaction.
    pub fn lock(
        &mut self,
        ledger: &mut Ledger,
        nonces: &mut std::collections::HashMap<Uuid, u64>,
    ) -> Result<Vec<Uuid>, crate::invariant::SettlementError> {
        if self.locked {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow funds are already locked".into(),
            ));
        }

        let pre_total = crate::invariant::total_balances(ledger);
        let mut tx_ids = Vec::new();

        let nonce = nonces.entry(self.buyer_id).or_insert(0);
        *nonce += 1;
        let tx = Transaction::new(
            TransactionKind::EscrowLock,
            self.buyer_id,
            self.platform_account_id,
            self.price,
            None,
            vec![],
            *nonce,
        );
        let tx_id = ledger.append(tx).map_err(|e| {
            crate::invariant::SettlementError::LedgerError(e.to_string())
        })?;
        tx_ids.push(tx_id);

        let post_total = crate::invariant::total_balances(ledger);
        if pre_total != post_total {
            return Err(crate::invariant::SettlementError::ConservationViolation {
                expected: pre_total,
                actual: post_total,
            });
        }

        self.lock_tx_ids = tx_ids.clone();
        self.locked = true;
        Ok(tx_ids)
    }

    /// Release escrow to seller. Atomically moves funds on the ledger:
    ///   platform -> seller: price - fee
    ///   platform -> platform (retains fee in-place, no move needed)
    ///
    /// Conservation: total_ledger_balances unchanged.
    pub fn release(
        &mut self,
        ledger: &mut Ledger,
        nonces: &mut std::collections::HashMap<Uuid, u64>,
    ) -> Result<Vec<Uuid>, crate::invariant::SettlementError> {
        if self.state != EscrowState::Pending {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow is not in Pending state".into(),
            ));
        }
        if !self.locked {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow funds have not been locked yet".into(),
            ));
        }

        let pre_total = crate::invariant::total_balances(ledger);
        let mut tx_ids = Vec::new();

        let seller_proceeds = self.seller_proceeds();

        // Transfer seller proceeds from platform to seller (if non-zero)
        if !seller_proceeds.is_zero() {
            let nonce = nonces.entry(self.platform_account_id).or_insert(0);
            *nonce += 1;
            let tx = Transaction::new(
                TransactionKind::EscrowRelease,
                self.platform_account_id,
                self.seller_id,
                seller_proceeds,
                None,
                vec![],
                *nonce,
            );
            let tx_id = ledger.append(tx).map_err(|e| {
                crate::invariant::SettlementError::LedgerError(e.to_string())
            })?;
            tx_ids.push(tx_id);
        }

        // If there's a platform fee, transfer from escrow holding to platform's own account.
        // In this design the platform_account IS the treasury, so the fee stays in-place.
        // If a separate fee destination were needed, we'd add another transfer here.

        let post_total = crate::invariant::total_balances(ledger);
        if pre_total != post_total {
            return Err(crate::invariant::SettlementError::ConservationViolation {
                expected: pre_total,
                actual: post_total,
            });
        }

        self.state = EscrowState::Released;
        self.released_at = Some(Utc::now());
        Ok(tx_ids)
    }

    /// Refund escrow to buyer. Atomically moves funds on the ledger:
    ///   platform -> buyer: price
    ///
    /// Conservation: total_ledger_balances unchanged.
    pub fn refund(
        &mut self,
        ledger: &mut Ledger,
        nonces: &mut std::collections::HashMap<Uuid, u64>,
    ) -> Result<Vec<Uuid>, crate::invariant::SettlementError> {
        if self.state != EscrowState::Pending {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow is not in Pending state".into(),
            ));
        }
        if !self.locked {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "escrow funds have not been locked yet".into(),
            ));
        }

        let pre_total = crate::invariant::total_balances(ledger);
        let mut tx_ids = Vec::new();

        // Transfer full price back from platform to buyer
        let nonce = nonces.entry(self.platform_account_id).or_insert(0);
        *nonce += 1;
        let tx = Transaction::new(
            TransactionKind::EscrowRefund,
            self.platform_account_id,
            self.buyer_id,
            self.price,
            None,
            vec![],
            *nonce,
        );
        let tx_id = ledger.append(tx).map_err(|e| {
            crate::invariant::SettlementError::LedgerError(e.to_string())
        })?;
        tx_ids.push(tx_id);

        let post_total = crate::invariant::total_balances(ledger);
        if pre_total != post_total {
            return Err(crate::invariant::SettlementError::ConservationViolation {
                expected: pre_total,
                actual: post_total,
            });
        }

        self.state = EscrowState::Refunded;
        self.refunded_at = Some(Utc::now());
        Ok(tx_ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use koinon_core::transaction::{Transaction, TransactionKind};
    use koinon_ledger::Ledger;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    fn setup_funded_escrow(
        price: Koin,
        fee: Koin,
    ) -> (Escrow, Ledger, std::collections::HashMap<Uuid, u64>) {
        let mut ledger = Ledger::new();
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let platform = Uuid::new_v4();

        // Fund buyer with the price
        ledger
            .append(Transaction::new(
                TransactionKind::Deposit,
                Uuid::nil(),
                buyer,
                price,
                None,
                vec![],
                1,
            ))
            .unwrap();

        let mut escrow = Escrow::new(buyer, seller, platform, price, fee).unwrap();
        let mut nonces = std::collections::HashMap::new();
        // Lock the escrow — moves buyer's funds to platform
        escrow.lock(&mut ledger, &mut nonces).unwrap();
        (escrow, ledger, nonces)
    }

    #[test]
    fn create_escrow() {
        let (escrow, _, _) = setup_funded_escrow(koin("50.00"), koin("2.50"));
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
    fn release_moves_funds_and_conserves() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("100.00"), koin("5.00"));

        let pre = crate::invariant::total_balances(&ledger);
        escrow.release(&mut ledger, &mut nonces).unwrap();
        let post = crate::invariant::total_balances(&ledger);

        assert_eq!(escrow.state, EscrowState::Released);
        assert!(escrow.released_at.is_some());
        assert_eq!(pre, post, "conservation must hold");
    }

    #[test]
    fn refund_moves_funds_and_conserves() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("100.00"), koin("5.00"));

        let pre = crate::invariant::total_balances(&ledger);
        escrow.refund(&mut ledger, &mut nonces).unwrap();
        let post = crate::invariant::total_balances(&ledger);

        assert_eq!(escrow.state, EscrowState::Refunded);
        assert!(escrow.refunded_at.is_some());
        assert_eq!(pre, post, "conservation must hold");
    }

    #[test]
    fn zero_fee_all_goes_to_seller() {
        let (escrow, _, _) = setup_funded_escrow(koin("100.00"), Koin::ZERO);
        assert_eq!(escrow.seller_proceeds(), koin("100.00"));
    }

    #[test]
    fn fee_equals_price_all_goes_to_platform() {
        let (escrow, _, _) = setup_funded_escrow(koin("100.00"), koin("100.00"));
        assert_eq!(escrow.seller_proceeds(), Koin::ZERO);
    }

    #[test]
    fn double_release_fails() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("50.00"), koin("2.50"));
        escrow.release(&mut ledger, &mut nonces).unwrap();
        let result = escrow.release(&mut ledger, &mut nonces);
        assert!(result.is_err());
    }

    #[test]
    fn double_refund_fails() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("50.00"), koin("2.50"));
        escrow.refund(&mut ledger, &mut nonces).unwrap();
        let result = escrow.refund(&mut ledger, &mut nonces);
        assert!(result.is_err());
    }

    #[test]
    fn refund_after_release_fails() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("50.00"), koin("2.50"));
        escrow.release(&mut ledger, &mut nonces).unwrap();
        let result = escrow.refund(&mut ledger, &mut nonces);
        assert!(result.is_err());
    }

    #[test]
    fn release_after_refund_fails() {
        let (mut escrow, mut ledger, mut nonces) =
            setup_funded_escrow(koin("50.00"), koin("2.50"));
        escrow.refund(&mut ledger, &mut nonces).unwrap();
        let result = escrow.release(&mut ledger, &mut nonces);
        assert!(result.is_err());
    }
}
