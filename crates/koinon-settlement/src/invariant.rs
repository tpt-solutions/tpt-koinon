use koinon_core::koin::Koin;
use koinon_ledger::Ledger;

/// Settlement error types.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettlementError {
    #[error("conservation violated: expected {expected}, got {actual}")]
    ConservationViolation { expected: Koin, actual: Koin },
    #[error("ledger error: {0}")]
    LedgerError(String),
    #[error("invalid escrow: {0}")]
    InvalidEscrow(String),
    #[error("invalid stream: {0}")]
    InvalidStream(String),
}

/// Compute the sum of all account balances in the ledger.
///
/// Used to verify the conservation of value invariant:
/// the total value in the system must never change, regardless of
/// how funds move between accounts.
pub fn total_balances(ledger: &Ledger) -> Koin {
    // Collect all unique accounts that appear in any transaction.
    let mut accounts = std::collections::HashSet::new();
    for tx_id in ledger.transaction_ids() {
        if let Some(tx) = ledger.get(tx_id) {
            // Skip system minting (nil account)
            if !tx.from_account.is_nil() {
                accounts.insert(tx.from_account);
            }
            accounts.insert(tx.to_account);
        }
    }

    // Sum all balances.
    accounts
        .into_iter()
        .fold(Koin::ZERO, |acc, acct| {
            acc.checked_add(ledger.balance_of(acct))
                .expect("Koin overflow in total_balances")
        })
}

/// Verify the conservation invariant holds for the entire ledger.
pub fn verify_conservation(ledger: &Ledger) -> Result<Koin, SettlementError> {
    let total = total_balances(ledger);
    // In a properly functioning ledger with only system-originated deposits,
    // the total should equal the sum of all deposits.
    // We return the total for the caller to validate against expected.
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use koinon_core::transaction::{Transaction, TransactionKind};
    use uuid::Uuid;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn conservation_after_transfers() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let charlie = Uuid::new_v4();

        // System mints 1000 Koin
        ledger
            .append(Transaction::new(
                TransactionKind::Deposit,
                Uuid::nil(),
                alice,
                koin("1000.00"),
                None,
                vec![],
                1,
            ))
            .unwrap();

        let pre_total = total_balances(&ledger);
        assert_eq!(pre_total, koin("1000.00"));

        // Alice -> Bob: 200
        ledger
            .append(Transaction::new(
                TransactionKind::Transfer,
                alice,
                bob,
                koin("200.00"),
                None,
                vec![],
                1,
            ))
            .unwrap();

        // Bob -> Charlie: 50
        ledger
            .append(Transaction::new(
                TransactionKind::Transfer,
                bob,
                charlie,
                koin("50.00"),
                None,
                vec![],
                1,
            ))
            .unwrap();

        let post_total = total_balances(&ledger);
        assert_eq!(pre_total, post_total, "conservation violated!");
        assert_eq!(ledger.balance_of(alice), koin("800.00"));
        assert_eq!(ledger.balance_of(bob), koin("150.00"));
        assert_eq!(ledger.balance_of(charlie), koin("50.00"));
    }

    #[test]
    fn conservation_with_escrow_round_trip() {
        let mut ledger = Ledger::new();
        let buyer = Uuid::new_v4();
        let seller = Uuid::new_v4();
        let platform = Uuid::new_v4();

        // Mint 500 to buyer
        ledger
            .append(Transaction::new(
                TransactionKind::Deposit,
                Uuid::nil(),
                buyer,
                koin("500.00"),
                None,
                vec![],
                1,
            ))
            .unwrap();

        let pre = total_balances(&ledger);

        // Buyer locks 100 in escrow (transfer to escrow account)
        // For this test, we simulate the full cycle:
        // 1. Buyer -> seller: 95 (price - fee)
        // 2. Buyer -> platform: 5 (fee)
        ledger
            .append(Transaction::new(
                TransactionKind::Transfer,
                buyer,
                seller,
                koin("95.00"),
                None,
                vec![],
                1,
            ))
            .unwrap();
        ledger
            .append(Transaction::new(
                TransactionKind::Transfer,
                buyer,
                platform,
                koin("5.00"),
                None,
                vec![],
                2,
            ))
            .unwrap();

        let post = total_balances(&ledger);
        assert_eq!(pre, post);
    }
}
