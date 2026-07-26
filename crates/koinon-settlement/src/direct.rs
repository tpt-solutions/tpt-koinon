use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::Ledger;
use uuid::Uuid;

/// A direct agent-to-agent transfer. The simplest payment type.
///
/// Invariant (conservation of value):
///   sender_balance_after == sender_balance_before - amount
///   receiver_balance_after == receiver_balance_before + amount
///   sum(all_balances) unchanged
#[derive(Debug, Clone)]
pub struct DirectTransfer {
    pub from: Uuid,
    pub to: Uuid,
    pub amount: Koin,
    pub mandate_id: Option<Uuid>,
}

impl DirectTransfer {
    pub fn new(from: Uuid, to: Uuid, amount: Koin) -> Result<Self, crate::invariant::SettlementError> {
        if amount <= Koin::ZERO {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "transfer amount must be positive".into(),
            ));
        }
        if from == to {
            return Err(crate::invariant::SettlementError::InvalidEscrow(
                "cannot transfer to self".into(),
            ));
        }
        Ok(Self {
            from,
            to,
            amount,
            mandate_id: None,
        })
    }

    /// Execute the transfer against the ledger.
    /// Returns the transaction ID on success.
    pub fn execute(
        self,
        ledger: &mut Ledger,
        nonce: u64,
    ) -> Result<Uuid, crate::invariant::SettlementError> {
        // Verify conservation invariant: sum of balances must not change.
        let pre_total = crate::invariant::total_balances(ledger);

        let tx = Transaction::new(
            TransactionKind::Transfer,
            self.from,
            self.to,
            self.amount,
            self.mandate_id,
            vec![],
            nonce,
        );
        let tx_id = ledger
            .append(tx)
            .map_err(|e| crate::invariant::SettlementError::LedgerError(e.to_string()))?;

        let post_total = crate::invariant::total_balances(ledger);
        if pre_total != post_total {
            return Err(crate::invariant::SettlementError::ConservationViolation {
                expected: pre_total,
                actual: post_total,
            });
        }

        Ok(tx_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn direct_transfer_conserves_value() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        // Fund alice
        let deposit = Transaction::new(
            TransactionKind::Deposit,
            Uuid::nil(),
            alice,
            koin("100.00"),
            None,
            vec![],
            1,
        );
        ledger.append(deposit).unwrap();

        // Transfer 25.50 from alice to bob
        let xfer = DirectTransfer::new(alice, bob, koin("25.50")).unwrap();
        xfer.execute(&mut ledger, 1).unwrap();

        assert_eq!(ledger.balance_of(alice), koin("74.50"));
        assert_eq!(ledger.balance_of(bob), koin("25.50"));
    }
}
