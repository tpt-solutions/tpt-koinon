use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Accumulates several micropayment checkpoints into a single ledger write.
///
/// Instead of writing N transactions for N stream checkpoints, the batcher
/// aggregates all pending amounts by (payer, payee) pair and produces a
/// single net transaction per pair.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct BatchSettlement {
    /// Pending net amounts indexed by (payer, payee).
    pending: Vec<BatchEntry>,
}

/// A single pending batch entry: net amount owed from payer to payee.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchEntry {
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    pub total_amount: Koin,
    pub first_accrued: DateTime<Utc>,
    pub checkpoint_count: u64,
}

impl BatchEntry {
    pub fn new(payer_id: Uuid, payee_id: Uuid, amount: Koin) -> Self {
        Self {
            payer_id,
            payee_id,
            total_amount: amount,
            first_accrued: Utc::now(),
            checkpoint_count: 1,
        }
    }
}

impl BatchSettlement {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
        }
    }

    /// Add a micropayment amount to the batch.
    ///
    /// Instead of executing a ledger transaction immediately, we accumulate
    /// the amount. Multiple checkpoints between the same payer/payee are
    /// merged into a single entry.
    pub fn accumulate(&mut self, payer_id: Uuid, payee_id: Uuid, amount: Koin) {
        if amount.is_zero() || amount.is_negative() {
            return;
        }
        for entry in &mut self.pending {
            if entry.payer_id == payer_id && entry.payee_id == payee_id {
                if let Some(sum) = entry.total_amount.checked_add(amount) {
                    entry.total_amount = sum;
                }
                entry.checkpoint_count += 1;
                return;
            }
        }
        self.pending.push(BatchEntry::new(payer_id, payee_id, amount));
    }

    /// Settle all accumulated batch entries, producing net transactions.
    ///
    /// Returns a list of transactions and clears the pending batch.
    /// Each entry produces one Transaction with kind `BatchSettlement`.
    pub fn settle(&mut self, nonce_base: u64) -> Vec<Transaction> {
        let mut transactions = Vec::with_capacity(self.pending.len());
        for (i, entry) in self.pending.drain(..).enumerate() {
            if entry.total_amount.is_zero() {
                continue;
            }
            let tx = Transaction::new(
                TransactionKind::Stream,
                entry.payer_id,
                entry.payee_id,
                entry.total_amount,
                None,
                Vec::new(),
                nonce_base + i as u64,
            );
            transactions.push(tx);
        }
        transactions
    }

    /// Settle only entries that have reached a minimum accumulated amount.
    ///
    /// This implements a configurable aggregation threshold, allowing very
    /// small micropayments to be deferred until they cross a meaningful value.
    pub fn settle_minimum(&mut self, min_amount: Koin, nonce_base: u64) -> Vec<Transaction> {
        let mut transactions = Vec::new();
        let mut remaining = Vec::new();

        for entry in self.pending.drain(..) {
            if entry.total_amount >= min_amount {
                let tx = Transaction::new(
                    TransactionKind::Stream,
                    entry.payer_id,
                    entry.payee_id,
                    entry.total_amount,
                    None,
                    Vec::new(),
                    nonce_base + transactions.len() as u64,
                );
                transactions.push(tx);
            } else {
                remaining.push(entry);
            }
        }

        self.pending = remaining;
        transactions
    }

    /// Total number of pending batch entries.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Total pending amount across all entries.
    pub fn total_pending(&self) -> Koin {
        self.pending
            .iter()
            .fold(Koin::ZERO, |acc, e| acc.checked_add(e.total_amount).unwrap_or(acc))
    }

    /// Clear all pending entries without settling.
    pub fn clear(&mut self) {
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn koin(s: &str) -> Koin {
        Koin::from_decimal(s).unwrap()
    }

    #[test]
    fn accumulate_and_settle() {
        let mut batch = BatchSettlement::new();
        let payer = Uuid::new_v4();
        let payee = Uuid::new_v4();

        batch.accumulate(payer, payee, koin("0.001000"));
        batch.accumulate(payer, payee, koin("0.002000"));
        batch.accumulate(payer, payee, koin("0.003000"));

        assert_eq!(batch.pending_count(), 1);
        assert_eq!(batch.total_pending(), koin("0.006000"));

        let txs = batch.settle(0);
        assert_eq!(txs.len(), 1);
        assert_eq!(txs[0].amount, koin("0.006000"));
        assert_eq!(txs[0].from_account, payer);
        assert_eq!(txs[0].to_account, payee);
        assert_eq!(batch.pending_count(), 0);
    }

    #[test]
    fn separate_pairs_separate_entries() {
        let mut batch = BatchSettlement::new();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let c = Uuid::new_v4();

        batch.accumulate(a, b, koin("0.001000"));
        batch.accumulate(a, c, koin("0.002000"));

        assert_eq!(batch.pending_count(), 2);

        let txs = batch.settle(0);
        assert_eq!(txs.len(), 2);
    }

    #[test]
    fn minimum_threshold() {
        let mut batch = BatchSettlement::new();
        let payer = Uuid::new_v4();
        let payee = Uuid::new_v4();

        batch.accumulate(payer, payee, koin("0.000100"));
        batch.accumulate(payer, payee, koin("0.000200"));
        // Below minimum of 0.001 — should stay pending
        let txs = batch.settle_minimum(koin("0.001000"), 0);
        assert_eq!(txs.len(), 0);
        assert_eq!(batch.pending_count(), 1);

        // Add more to reach threshold
        batch.accumulate(payer, payee, koin("0.000800"));
        let txs = batch.settle_minimum(koin("0.001000"), 0);
        assert_eq!(txs.len(), 1);
        assert_eq!(txs[0].amount, koin("0.001100"));
        assert_eq!(batch.pending_count(), 0);
    }

    #[test]
    fn zero_amount_ignored() {
        let mut batch = BatchSettlement::new();
        let payer = Uuid::new_v4();
        let payee = Uuid::new_v4();

        batch.accumulate(payer, payee, Koin::ZERO);
        assert_eq!(batch.pending_count(), 0);
    }

    #[test]
    fn clear_resets() {
        let mut batch = BatchSettlement::new();
        let payer = Uuid::new_v4();
        let payee = Uuid::new_v4();

        batch.accumulate(payer, payee, koin("0.005000"));
        assert_eq!(batch.pending_count(), 1);

        batch.clear();
        assert_eq!(batch.pending_count(), 0);
        assert_eq!(batch.total_pending(), Koin::ZERO);
    }
}
