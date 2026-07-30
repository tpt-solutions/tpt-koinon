//! koinon-persistence: Persistence layer for tpt-koinon.
//!
//! When the `postgres` feature is enabled, provides Postgres-wire persistence
//! via TPT Keystone. Without the feature, only common types are available.
//!
//! # Feature flags
//!
//! - `postgres` — enables `PersistentLedger` backed by a Postgres-compatible database
//!
//! # Schema (postgres feature)
//!
//! Run `PersistentLedger::connect()` to create the required tables:
//!
//! - `koinon_accounts` — account balances
//! - `koinon_transactions` — append-only transaction log (the DAG)
//! - `koinon_escrows` — escrow state machine
//! - `koinon_streams` — streaming payment state

use koinon_core::koin::Koin;
use koinon_core::transaction::Transaction;
use std::collections::HashMap;
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("insufficient balance: account {account_id} has {available} but needs {needed}")]
    InsufficientBalance {
        account_id: uuid::Uuid,
        available: Koin,
        needed: Koin,
    },
    #[error("nonce too low for account {account_id}: expected {expected}, got {actual}")]
    NonceTooLow {
        account_id: uuid::Uuid,
        expected: u64,
        actual: u64,
    },
    #[cfg(feature = "postgres")]
    #[error("pool config error: {0}")]
    PoolConfig(String),
}

/// Configuration for connecting to a Keystone/Postgres instance.
#[derive(Debug, Clone)]
pub struct KeystoneConfig {
    pub host: String,
    pub port: u16,
    pub dbname: String,
    pub user: String,
    pub password: String,
}

impl Default for KeystoneConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 5432,
            dbname: "koinon".into(),
            user: "tpt".into(),
            password: "".into(),
        }
    }
}

/// In-memory persistence fallback (always available, no Postgres needed).
///
/// This provides a simple file-backed or memory-only persistence layer
/// that can be used without a Postgres database.
pub struct MemoryPersistence {
    accounts: HashMap<Uuid, Koin>,
    nonces: HashMap<Uuid, u64>,
    transactions: Vec<Transaction>,
}

impl MemoryPersistence {
    pub fn new() -> Self {
        Self {
            accounts: HashMap::new(),
            nonces: HashMap::new(),
            transactions: Vec::new(),
        }
    }

    pub fn insert_account(&mut self, id: Uuid) {
        self.accounts.entry(id).or_insert(Koin::ZERO);
    }

    pub fn get_balance(&self, id: &Uuid) -> Koin {
        self.accounts.get(id).copied().unwrap_or(Koin::ZERO)
    }

    pub fn fund_account(&mut self, account_id: Uuid, amount: Koin) {
        let entry = self.accounts.entry(account_id).or_insert(Koin::ZERO);
        *entry = entry.checked_add(amount).expect("Koin overflow in fund_account");
    }

    pub fn debit_account(&mut self, account_id: Uuid, amount: Koin) -> Result<(), PersistenceError> {
        let balance = self.accounts.get(&account_id).copied().unwrap_or(Koin::ZERO);
        if balance < amount {
            return Err(PersistenceError::InsufficientBalance {
                account_id,
                available: balance,
                needed: amount,
            });
        }
        let entry = self.accounts.entry(account_id).or_insert(Koin::ZERO);
        *entry = entry.checked_sub(amount).expect("Koin underflow in debit_account");
        Ok(())
    }

    pub fn credit_account(&mut self, account_id: Uuid, amount: Koin) {
        let entry = self.accounts.entry(account_id).or_insert(Koin::ZERO);
        *entry = entry.checked_add(amount).expect("Koin overflow in credit_account");
    }

    pub fn get_nonce(&self, id: &Uuid) -> u64 {
        self.nonces.get(id).copied().unwrap_or(0)
    }

    pub fn increment_nonce(&mut self, id: Uuid) -> u64 {
        let n = self.nonces.entry(id).or_insert(0);
        *n += 1;
        *n
    }

    pub fn record_transaction(&mut self, tx: Transaction) {
        self.transactions.push(tx);
    }

    pub fn all_accounts(&self) -> &HashMap<Uuid, Koin> {
        &self.accounts
    }

    pub fn all_transactions(&self) -> &[Transaction] {
        &self.transactions
    }
}

impl Default for MemoryPersistence {
    fn default() -> Self {
        Self::new()
    }
}

// ── Postgres-backed persistence ──────────────────────────────────

#[cfg(feature = "postgres")]
mod postgres_impl {
    use deadpool_postgres::{Config, Pool, Runtime};
    use koinon_core::koin::Koin;
    use koinon_core::transaction::{Transaction, TransactionKind};
    use tokio_postgres::NoTls;
    use uuid::Uuid;

    use super::{KeystoneConfig, PersistenceError};

    /// SQL schema for the koinon ledger.
    const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS koinon_accounts (
    id          UUID PRIMARY KEY,
    balance     NUMERIC NOT NULL DEFAULT 0,
    nonce       BIGINT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS koinon_transactions (
    id              UUID PRIMARY KEY,
    kind            TEXT NOT NULL,
    from_account    UUID NOT NULL,
    to_account      UUID NOT NULL,
    amount_raw      NUMERIC NOT NULL,
    mandate_id      UUID,
    parent_tx_ids   UUID[] NOT NULL DEFAULT '{}',
    nonce           BIGINT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (from_account) REFERENCES koinon_accounts(id),
    FOREIGN KEY (to_account)   REFERENCES koinon_accounts(id)
);

CREATE TABLE IF NOT EXISTS koinon_escrows (
    id              UUID PRIMARY KEY,
    buyer_id        UUID NOT NULL,
    seller_id       UUID NOT NULL,
    platform_id     UUID NOT NULL,
    price_raw       NUMERIC NOT NULL,
    fee_raw         NUMERIC NOT NULL,
    state           TEXT NOT NULL DEFAULT 'Pending',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    released_at     TIMESTAMPTZ,
    refunded_at     TIMESTAMPTZ,
    FOREIGN KEY (buyer_id)    REFERENCES koinon_accounts(id),
    FOREIGN KEY (seller_id)   REFERENCES koinon_accounts(id),
    FOREIGN KEY (platform_id) REFERENCES koinon_accounts(id)
);

CREATE TABLE IF NOT EXISTS koinon_streams (
    id                      UUID PRIMARY KEY,
    payer_id                UUID NOT NULL,
    payee_id                UUID NOT NULL,
    rate_per_second_raw     NUMERIC NOT NULL,
    max_total_raw           NUMERIC NOT NULL,
    total_streamed_raw      NUMERIC NOT NULL DEFAULT 0,
    state                   TEXT NOT NULL DEFAULT 'Active',
    started_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_checkpoint         TIMESTAMPTZ NOT NULL DEFAULT now(),
    terminated_at           TIMESTAMPTZ,
    FOREIGN KEY (payer_id) REFERENCES koinon_accounts(id),
    FOREIGN KEY (payee_id) REFERENCES koinon_accounts(id)
);
"#;

    /// Persistent ledger backed by TPT Keystone (Postgres wire protocol).
    pub struct PersistentLedger {
        pool: Pool,
    }

    impl PersistentLedger {
        /// Connect to Keystone and initialize the schema.
        pub async fn connect(config: &KeystoneConfig) -> Result<Self, PersistenceError> {
            let mut cfg = Config::new();
            cfg.host = Some(config.host.clone());
            cfg.port = Some(config.port);
            cfg.dbname = Some(config.dbname.clone());
            cfg.user = Some(config.user.clone());
            cfg.password = Some(config.password.clone());

            let pool = cfg
                .create_pool(Some(Runtime::Tokio1), NoTls)
                .map_err(|e| PersistenceError::PoolConfig(e.to_string()))?;

            let client = pool.get().await?;
            client.execute(SCHEMA_SQL, &[]).await?;

            tracing::info!(
                host = %config.host,
                port = config.port,
                dbname = %config.dbname,
                "Connected to Keystone"
            );

            Ok(Self { pool })
        }

        pub async fn insert_account(&self, id: Uuid) -> Result<(), PersistenceError> {
            let client = self.pool.get().await?;
            client
                .execute(
                    "INSERT INTO koinon_accounts (id, balance) VALUES ($1, 0) ON CONFLICT (id) DO NOTHING",
                    &[&id],
                )
                .await?;
            Ok(())
        }

        /// Helper to convert i128 to i64 with overflow check.
        fn raw_to_i64(v: i128) -> Result<i64, PersistenceError> {
            i64::try_from(v).map_err(|_| {
                let msg = format!("Koin value {} exceeds i64 range, use NUMERIC instead", v);
                PersistenceError::PoolConfig(msg)
            })
        }

        pub async fn get_balance(&self, id: Uuid) -> Result<Koin, PersistenceError> {
            let client = self.pool.get().await?;
            let row = client
                .query_one("SELECT balance FROM koinon_accounts WHERE id = $1", &[&id])
                .await?;
            let raw: i64 = row.get(0);
            Ok(Koin::from_raw(raw as i128))
        }

        pub async fn fund_account(&self, account_id: Uuid, amount: Koin) -> Result<(), PersistenceError> {
            let client = self.pool.get().await?;
            let raw_i64 = Self::raw_to_i64(amount.raw())?;
            client
                .execute(
                    "INSERT INTO koinon_accounts (id, balance) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET balance = koinon_accounts.balance + $2",
                    &[&account_id, &raw_i64],
                )
                .await?;
            Ok(())
        }

        pub async fn persist_transaction(&self, tx: &Transaction) -> Result<(), PersistenceError> {
            let mut client = self.pool.get().await?;
            let txn = client.transaction().await?;

            if !tx.from_account.is_nil() {
                let row = txn
                    .query_one(
                        "SELECT balance, nonce FROM koinon_accounts WHERE id = $1",
                        &[&tx.from_account],
                    )
                    .await?;

                let db_balance: i64 = row.get(0);
                let db_nonce: i64 = row.get(1);

                let expected_nonce = (db_nonce as u64) + 1;
                if tx.nonce != expected_nonce {
                    return Err(PersistenceError::NonceTooLow {
                        account_id: tx.from_account,
                        expected: expected_nonce,
                        actual: tx.nonce,
                    });
                }

                let balance = Koin::from_raw(db_balance as i128);
                if balance < tx.amount {
                    return Err(PersistenceError::InsufficientBalance {
                        account_id: tx.from_account,
                        available: balance,
                        needed: tx.amount,
                    });
                }

                let amount_raw_i64 = Self::raw_to_i64(tx.amount.raw())?;
                txn.execute(
                    "UPDATE koinon_accounts SET balance = balance - $1, nonce = nonce + 1 WHERE id = $2",
                    &[&amount_raw_i64, &tx.from_account],
                )
                .await?;
            }

            let amount_raw_i64 = Self::raw_to_i64(tx.amount.raw())?;
            txn.execute(
                "UPDATE koinon_accounts SET balance = balance + $1 WHERE id = $2",
                &[&amount_raw_i64, &tx.to_account],
            )
            .await?;

            let kind_str = match tx.kind {
                TransactionKind::Transfer => "Transfer",
                TransactionKind::Deposit => "Deposit",
                TransactionKind::Withdrawal => "Withdrawal",
                TransactionKind::EscrowLock => "EscrowLock",
                TransactionKind::EscrowRelease => "EscrowRelease",
                TransactionKind::EscrowRefund => "EscrowRefund",
                TransactionKind::Stream => "Stream",
            };
            let parent_ids_array: Vec<Uuid> = tx.parent_ids.clone();
            let amount_raw_i64 = Self::raw_to_i64(tx.amount.raw())?;
            txn.execute(
                "INSERT INTO koinon_transactions (id, kind, from_account, to_account, amount_raw, mandate_id, parent_tx_ids, nonce)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                &[
                    &tx.id,
                    &kind_str,
                    &tx.from_account,
                    &tx.to_account,
                    &amount_raw_i64,
                    &tx.mandate_id,
                    &parent_ids_array,
                    &(tx.nonce as i64),
                ],
            )
            .await?;

            txn.commit().await?;
            Ok(())
        }

        pub async fn persist_escrow(&self, escrow: &koinon_settlement::Escrow) -> Result<(), PersistenceError> {
            let client = self.pool.get().await?;
            let state_str = match escrow.state {
                koinon_settlement::EscrowState::Pending => "Pending",
                koinon_settlement::EscrowState::Released => "Released",
                koinon_settlement::EscrowState::Refunded => "Refunded",
            };
            let price_raw_i64 = Self::raw_to_i64(escrow.price.raw())?;
            let fee_raw_i64 = Self::raw_to_i64(escrow.platform_fee.raw())?;
            client
                .execute(
                    "INSERT INTO koinon_escrows (id, buyer_id, seller_id, platform_id, price_raw, fee_raw, state)
                     VALUES ($1, $2, $3, $4, $5, $6, $7)
                     ON CONFLICT (id) DO UPDATE SET state = $7",
                    &[
                        &escrow.id,
                        &escrow.buyer_id,
                        &escrow.seller_id,
                        &escrow.platform_account_id,
                        &price_raw_i64,
                        &fee_raw_i64,
                        &state_str,
                    ],
                )
                .await?;
            Ok(())
        }

        pub async fn persist_stream(&self, stream: &koinon_settlement::StreamingPayment) -> Result<(), PersistenceError> {
            let client = self.pool.get().await?;
            let state_str = match stream.state {
                koinon_settlement::StreamState::Active => "Active",
                koinon_settlement::StreamState::Paused => "Paused",
                koinon_settlement::StreamState::Terminated => "Terminated",
            };
            let rate_i64 = Self::raw_to_i64(stream.rate_per_second.raw())?;
            let max_i64 = Self::raw_to_i64(stream.max_total.raw())?;
            let total_i64 = Self::raw_to_i64(stream.total_streamed.raw())?;
            client
                .execute(
                    "INSERT INTO koinon_streams (id, payer_id, payee_id, rate_per_second_raw, max_total_raw, total_streamed_raw, state)
                     VALUES ($1, $2, $3, $4, $5, $6, $7)
                     ON CONFLICT (id) DO UPDATE SET total_streamed_raw = $6, state = $7",
                    &[
                        &stream.id,
                        &stream.payer_id,
                        &stream.payee_id,
                        &rate_i64,
                        &max_i64,
                        &total_i64,
                        &state_str,
                    ],
                )
                .await?;
            Ok(())
        }

        pub async fn load_accounts(&self) -> Result<HashMap<Uuid, Koin>, PersistenceError> {
            let client = self.pool.get().await?;
            let rows = client
                .query("SELECT id, balance FROM koinon_accounts", &[])
                .await?;
            let mut accounts = HashMap::new();
            for row in rows {
                let id: Uuid = row.get(0);
                let balance: i64 = row.get(1);
                accounts.insert(id, Koin::from_raw(balance as i128));
            }
            Ok(accounts)
        }

        pub async fn load_transactions(&self) -> Result<Vec<Transaction>, PersistenceError> {
            let client = self.pool.get().await?;
            let rows = client
                .query(
                    "SELECT id, kind, from_account, to_account, amount_raw, mandate_id, parent_tx_ids, nonce
                     FROM koinon_transactions ORDER BY created_at",
                    &[],
                )
                .await?;
            let mut txns = Vec::new();
            for row in rows {
                let kind_str: String = row.get(1);
                let kind = match kind_str.as_str() {
                    "Transfer" => TransactionKind::Transfer,
                    "Deposit" => TransactionKind::Deposit,
                    "Withdrawal" => TransactionKind::Withdrawal,
                    "EscrowLock" => TransactionKind::EscrowLock,
                    "EscrowRelease" => TransactionKind::EscrowRelease,
                    "EscrowRefund" => TransactionKind::EscrowRefund,
                    "Stream" => TransactionKind::Stream,
                    _ => TransactionKind::Transfer,
                };
                let amount_raw: i64 = row.get(4);
                let nonce_raw: i64 = row.get(7);
                let parent_ids: Vec<Uuid> = row.get(6);
                txns.push(Transaction::new(
                    kind,
                    row.get(2),
                    row.get(3),
                    Koin::from_raw(amount_raw as i128),
                    row.get(5),
                    parent_ids,
                    nonce_raw as u64,
                ));
            }
            Ok(txns)
        }

        pub async fn load_nonces(&self) -> Result<HashMap<Uuid, u64>, PersistenceError> {
            let client = self.pool.get().await?;
            let rows = client
                .query("SELECT id, nonce FROM koinon_accounts", &[])
                .await?;
            let mut nonces = HashMap::new();
            for row in rows {
                let id: Uuid = row.get(0);
                let nonce: i64 = row.get(1);
                nonces.insert(id, nonce as u64);
            }
            Ok(nonces)
        }

        pub fn pool(&self) -> &Pool {
            &self.pool
        }
    }
}

// Re-export Postgres types when feature is enabled
#[cfg(feature = "postgres")]
pub use postgres_impl::PersistentLedger;

#[cfg(feature = "postgres")]
impl From<deadpool_postgres::PoolError> for PersistenceError {
    fn from(e: deadpool_postgres::PoolError) -> Self {
        Self::PoolConfig(e.to_string())
    }
}

#[cfg(feature = "postgres")]
impl From<tokio_postgres::Error> for PersistenceError {
    fn from(e: tokio_postgres::Error) -> Self {
        Self::PoolConfig(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_values() {
        let cfg = KeystoneConfig::default();
        assert_eq!(cfg.host, "127.0.0.1");
        assert_eq!(cfg.port, 5432);
        assert_eq!(cfg.dbname, "koinon");
        assert_eq!(cfg.user, "tpt");
        assert_eq!(cfg.password, "");
    }

    #[test]
    fn clone_keystone_config() {
        let cfg = KeystoneConfig::default();
        let cfg2 = cfg.clone();
        assert_eq!(cfg.host, cfg2.host);
        assert_eq!(cfg.port, cfg2.port);
    }

    #[test]
    fn debug_keystone_config() {
        let cfg = KeystoneConfig::default();
        let debug_str = format!("{:?}", cfg);
        assert!(debug_str.contains("KeystoneConfig"));
        assert!(debug_str.contains("127.0.0.1"));
    }

    #[test]
    fn memory_persistence_fund_and_debit() {
        let mut mem = MemoryPersistence::new();
        let id = Uuid::new_v4();
        mem.insert_account(id);
        mem.fund_account(id, Koin::from_raw(100));
        assert_eq!(mem.get_balance(&id), Koin::from_raw(100));
        mem.debit_account(id, Koin::from_raw(40)).unwrap();
        assert_eq!(mem.get_balance(&id), Koin::from_raw(60));
    }

    #[test]
    fn memory_persistence_debit_insufficient_balance() {
        let mut mem = MemoryPersistence::new();
        let id = Uuid::new_v4();
        mem.insert_account(id);
        mem.fund_account(id, Koin::from_raw(10));
        let result = mem.debit_account(id, Koin::from_raw(20));
        assert!(result.is_err());
    }

    #[test]
    fn memory_persistence_nonce_increments() {
        let mut mem = MemoryPersistence::new();
        let id = Uuid::new_v4();
        assert_eq!(mem.get_nonce(&id), 0);
        assert_eq!(mem.increment_nonce(id), 1);
        assert_eq!(mem.increment_nonce(id), 2);
    }
}
