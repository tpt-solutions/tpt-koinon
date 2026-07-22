use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::koin::Koin;

pub type TransactionId = Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransactionKind {
    /// Direct agent-to-agent transfer.
    Transfer,
    /// Fund deposit from principal.
    Deposit,
    /// Fund withdrawal by principal.
    Withdrawal,
    /// Locked in escrow until condition met.
    EscrowLock,
    /// Escrow released to seller.
    EscrowRelease,
    /// Escrow refunded to buyer.
    EscrowRefund,
    /// Streaming payment (ongoing micropayment).
    Stream,
}

/// A single entry in the append-only transaction DAG.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: TransactionId,
    pub kind: TransactionKind,
    pub from_account: Uuid,
    pub to_account: Uuid,
    pub amount: Koin,
    pub mandate_id: Option<Uuid>,
    pub category: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub parent_ids: Vec<TransactionId>,
    pub created_at: DateTime<Utc>,
    pub nonce: u64,
}

impl Transaction {
    pub fn new(
        kind: TransactionKind,
        from_account: Uuid,
        to_account: Uuid,
        amount: Koin,
        mandate_id: Option<Uuid>,
        parent_ids: Vec<TransactionId>,
        nonce: u64,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            from_account,
            to_account,
            amount,
            mandate_id,
            category: None,
            metadata: None,
            parent_ids,
            created_at: Utc::now(),
            nonce,
        }
    }
}
