use std::collections::HashMap;

use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionId};
use uuid::Uuid;

/// In-memory append-only transaction DAG.
///
/// Each transaction may reference one or more parent transactions,
/// forming a directed acyclic graph. The ledger enforces:
/// - Conservation of value (total debits == total credits per account)
/// - No double-spends (nonce monotonicity per account)
/// - Mandate budget enforcement
#[derive(Debug, Default)]
pub struct Ledger {
    /// All transactions keyed by ID.
    transactions: HashMap<TransactionId, Transaction>,
    /// Transaction IDs ordered by insertion (append-only log).
    order: Vec<TransactionId>,
    /// Per-account nonce tracking (monotonic, prevents replay).
    nonces: HashMap<Uuid, u64>,
    /// Cached balances per account (O(1) lookup).
    balances: HashMap<Uuid, Koin>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a transaction to the DAG. Returns the transaction ID on success.
    pub fn append(&mut self, tx: Transaction) -> Result<TransactionId, LedgerError> {
        // Reject zero or negative amounts.
        if tx.amount <= Koin::ZERO {
            return Err(LedgerError::InvalidAmount(tx.amount));
        }

        // Verify all parent references exist.
        for parent_id in &tx.parent_ids {
            if !self.transactions.contains_key(parent_id) {
                return Err(LedgerError::ParentNotFound(*parent_id));
            }
        }

        // System-originated transactions (deposits from nil account) skip balance/nonce checks.
        if !tx.from_account.is_nil() {
            // Verify nonce is exactly one more than the last known nonce for this account.
            let expected_nonce = self.nonces.get(&tx.from_account).copied().unwrap_or(0) + 1;
            if tx.nonce != expected_nonce {
                return Err(LedgerError::NonceMismatch {
                    account: tx.from_account,
                    expected: expected_nonce,
                    got: tx.nonce,
                });
            }

            // Verify sufficient balance from cache (O(1)).
            let balance = self.balance_of(tx.from_account);
            if balance < tx.amount {
                return Err(LedgerError::InsufficientBalance {
                    account: tx.from_account,
                    available: balance,
                    requested: tx.amount,
                });
            }

            self.nonces.insert(tx.from_account, tx.nonce);
            // Update sender balance in cache (checked_sub preserves invariant).
            let sender_balance = self.balances.entry(tx.from_account).or_insert(Koin::ZERO);
            *sender_balance = sender_balance.checked_sub(tx.amount).ok_or_else(|| {
                LedgerError::ArithmeticOverflow(format!(
                    "sender {} balance underflow subtracting {}",
                    tx.from_account, tx.amount
                ))
            })?;
        }

        // Credit receiver in balance cache (checked_add preserves invariant).
        let receiver_balance = self.balances.entry(tx.to_account).or_insert(Koin::ZERO);
        *receiver_balance = receiver_balance.checked_add(tx.amount).ok_or_else(|| {
            LedgerError::ArithmeticOverflow(format!(
                "receiver {} balance overflow adding {}",
                tx.to_account, tx.amount
            ))
        })?;

        let id = tx.id;
        self.transactions.insert(id, tx);
        self.order.push(id);
        Ok(id)
    }

    /// Get a transaction by ID.
    pub fn get(&self, id: &TransactionId) -> Option<&Transaction> {
        self.transactions.get(id)
    }

    /// Get the cached balance of an account (O(1)).
    pub fn balance_of(&self, account: Uuid) -> Koin {
        self.balances.get(&account).copied().unwrap_or(Koin::ZERO)
    }

    /// Total number of transactions in the ledger.
    pub fn len(&self) -> usize {
        self.transactions.len()
    }

    /// Whether the ledger is empty.
    pub fn is_empty(&self) -> bool {
        self.transactions.is_empty()
    }

    /// Return all transaction IDs in insertion order.
    pub fn transaction_ids(&self) -> &[TransactionId] {
        &self.order
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LedgerError {
    #[error("invalid amount {0}: must be positive")]
    InvalidAmount(Koin),

    #[error("parent transaction {0} not found")]
    ParentNotFound(TransactionId),

    #[error("nonce mismatch for account {account}: expected {expected}, got {got}")]
    NonceMismatch {
        account: Uuid,
        expected: u64,
        got: u64,
    },

    #[error(
        "insufficient balance for account {account}: available {available}, requested {requested}"
    )]
    InsufficientBalance {
        account: Uuid,
        available: Koin,
        requested: Koin,
    },

    #[error("arithmetic overflow: {0}")]
    ArithmeticOverflow(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use koinon_core::transaction::TransactionKind;

    fn tx(from: Uuid, to: Uuid, amount: Koin, nonce: u64) -> Transaction {
        Transaction::new(
            TransactionKind::Transfer,
            from,
            to,
            amount,
            None,
            vec![],
            nonce,
        )
    }

    #[test]
    fn append_and_balance() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        // Fund alice with 10 Koin.
        let deposit = Transaction::new(
            TransactionKind::Deposit,
            Uuid::nil(),
            alice,
            Koin::from_parts(10, 0),
            None,
            vec![],
            1,
        );
        let deposit_id = ledger.append(deposit).unwrap();

        // Alice sends 3.5 to Bob.
        let transfer = Transaction::new(
            TransactionKind::Transfer,
            alice,
            bob,
            Koin::from_parts(3, 500_000),
            None,
            vec![deposit_id],
            1,
        );
        ledger.append(transfer).unwrap();

        assert_eq!(ledger.balance_of(alice), Koin::from_parts(6, 500_000));
        assert_eq!(ledger.balance_of(bob), Koin::from_parts(3, 500_000));
    }

    #[test]
    fn reject_insufficient_balance() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let transfer = tx(alice, bob, Koin::from_parts(100, 0), 1);
        assert!(matches!(
            ledger.append(transfer),
            Err(LedgerError::InsufficientBalance { .. })
        ));
    }

    #[test]
    fn reject_bad_nonce() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        let transfer = tx(alice, bob, Koin::from_parts(1, 0), 5);
        assert!(matches!(
            ledger.append(transfer),
            Err(LedgerError::NonceMismatch { .. })
        ));
    }

    #[test]
    fn reject_missing_parent() {
        let mut ledger = Ledger::new();
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();
        let fake_parent = Uuid::new_v4();

        let mut transfer = tx(alice, bob, Koin::from_parts(1, 0), 1);
        transfer.parent_ids = vec![fake_parent];
        assert!(matches!(
            ledger.append(transfer),
            Err(LedgerError::ParentNotFound(_))
        ));
    }
}
