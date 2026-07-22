//! koinon-persistence: Postgres-wire persistence layer for tpt-koinon.
//!
//! Connects to a running TPT Keystone (or any Postgres-compatible database)
//! via the Postgres wire protocol to provide durable storage for the ledger,
//! accounts, and transactions.
//!
//! # Schema
//!
//! Run `PersistentLedger::init_schema()` to create the required tables:
//!
//! - `koinon_accounts` — account balances
//! - `koinon_transactions` — append-only transaction log (the DAG)
//! - `koinon_escrows` — escrow state machine
//! - `koinon_streams` — streaming payment state

use deadpool_postgres::{Config, Pool, Runtime};
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::Ledger;
use std::collections::HashMap;
use thiserror::Error;
use tokio_postgres::NoTls;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum PersistenceError {
    #[error("postgres error: {0}")]
    Postgres(#[from] tokio_postgres::Error),
    #[error("pool error: {0}")]
    Pool(#[from] deadpool_postgres::PoolError),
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

impl KeystoneConfig {
    /// Build a `deadpool-postgres` config from this.
    fn to_pool_config(&self) -> Config {
        let mut cfg = Config::new();
        cfg.host = Some(self.host.clone());
        cfg.port = Some(self.port);
        cfg.dbname = Some(self.dbname.clone());
        cfg.user = Some(self.user.clone());
        cfg.password = Some(self.password.clone());
        cfg
    }
}

/// SQL schema for the koinon ledger.
const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS koinon_accounts (
    id          UUID PRIMARY KEY,
    balance     BIGINT NOT NULL DEFAULT 0,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS koinon_transactions (
    id              UUID PRIMARY KEY,
    kind            TEXT NOT NULL,
    from_account    UUID NOT NULL,
    to_account      UUID NOT NULL,
    amount_raw      BIGINT NOT NULL,
    mandate_id      UUID,
    parent_tx_id    UUID,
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
    price_raw       BIGINT NOT NULL,
    fee_raw         BIGINT NOT NULL,
    state           TEXT NOT NULL DEFAULT 'Pending',
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    released_at     TIMESTAMPTZ,
    refunded_at     TIMESTAMPTZ,
    FOREIGN KEY (buyer_id)    REFERENCES koinon_accounts(id),
    FOREIGN KEY (seller_id)   REFERENCES koinon_accounts(id),
    FOREIGN KEY (platform_id) REFERENCES koinon_accounts(id)
);

CREATE TABLE IF NOT EXISTS koinon_streams (
    id                  UUID PRIMARY KEY,
    payer_id            UUID NOT NULL,
    payee_id            UUID NOT NULL,
    rate_per_second_raw BIGINT NOT NULL,
    max_total_raw       BIGINT NOT NULL,
    total_streamed_raw  BIGINT NOT NULL DEFAULT 0,
    state               TEXT NOT NULL DEFAULT 'Active',
    started_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_checkpoint     TIMESTAMPTZ NOT NULL DEFAULT now(),
    terminated_at       TIMESTAMPTZ,
    FOREIGN KEY (payer_id) REFERENCES koinon_accounts(id),
    FOREIGN KEY (payee_id) REFERENCES koinon_accounts(id)
);
"#;

/// Persistent ledger backed by TPT Keystone (Postgres wire protocol).
pub struct PersistentLedger {
    pool: Pool,
    /// In-memory ledger for fast reads (synced on writes).
    in_memory: Ledger,
}

impl PersistentLedger {
    /// Connect to Keystone and initialize the schema.
    pub async fn connect(config: &KeystoneConfig) -> Result<Self, PersistenceError> {
        let pool_cfg = config.to_pool_config();
        let pool = pool_cfg
            .create_pool(Some(Runtime::Tokio1), NoTls)
            .map_err(|e| PersistenceError::PoolConfig(e.to_string()))?;

        // Initialize schema
        let client = pool.get().await?;
        client.execute(SCHEMA_SQL, &[]).await?;

        tracing::info!(
            host = %config.host,
            port = config.port,
            dbname = %config.dbname,
            "Connected to Keystone"
        );

        Ok(Self {
            pool,
            in_memory: Ledger::new(),
        })
    }

    /// Insert an account into the database.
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

    /// Get an account balance from the database.
    pub async fn get_balance(&self, id: Uuid) -> Result<Koin, PersistenceError> {
        let client = self.pool.get().await?;
        let row = client
            .query_one(
                "SELECT balance FROM koinon_accounts WHERE id = $1",
                &[&id],
            )
            .await?;
        let raw: i64 = row.get(0);
        Ok(Koin::from_raw(raw as i128))
    }

    /// Fund an account (system deposit).
    pub async fn fund_account(
        &self,
        account_id: Uuid,
        amount: Koin,
    ) -> Result<(), PersistenceError> {
        let client = self.pool.get().await?;
        client
            .execute(
                "INSERT INTO koinon_accounts (id, balance) VALUES ($1, $2) ON CONFLICT (id) DO UPDATE SET balance = koinon_accounts.balance + $2",
                &[&account_id, &(amount.raw() as i64)],
            )
            .await?;
        Ok(())
    }

    /// Persist a transaction and update account balances atomically.
    pub async fn persist_transaction(&self, tx: &Transaction) -> Result<(), PersistenceError> {
        let mut client = self.pool.get().await?;

        // Begin transaction for atomicity
        let txn = client.transaction().await?;

        // Update balances
        if !tx.from_account.is_nil() {
            txn.execute(
                "UPDATE koinon_accounts SET balance = balance - $1 WHERE id = $2",
                &[&(tx.amount.raw() as i64), &tx.from_account],
            )
            .await?;
        }
        txn.execute(
            "UPDATE koinon_accounts SET balance = balance + $1 WHERE id = $2",
            &[&(tx.amount.raw() as i64), &tx.to_account],
        )
        .await?;

        // Insert transaction record
        let kind_str = match tx.kind {
            TransactionKind::Transfer => "Transfer",
            TransactionKind::Deposit => "Deposit",
            TransactionKind::Withdrawal => "Withdrawal",
            TransactionKind::EscrowLock => "EscrowLock",
            TransactionKind::EscrowRelease => "EscrowRelease",
            TransactionKind::EscrowRefund => "EscrowRefund",
            TransactionKind::Stream => "Stream",
        };
        let parent_id = tx.parent_ids.first().copied();
        txn.execute(
            "INSERT INTO koinon_transactions (id, kind, from_account, to_account, amount_raw, mandate_id, parent_tx_id, nonce)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            &[
                &tx.id,
                &kind_str,
                &tx.from_account,
                &tx.to_account,
                &(tx.amount.raw() as i64),
                &tx.mandate_id,
                &parent_id,
                &(tx.nonce as i64),
            ],
        )
        .await?;

        txn.commit().await?;
        Ok(())
    }

    /// Persist an escrow.
    pub async fn persist_escrow(
        &self,
        escrow: &koinon_settlement::Escrow,
    ) -> Result<(), PersistenceError> {
        let client = self.pool.get().await?;
        let state_str = match escrow.state {
            koinon_settlement::EscrowState::Pending => "Pending",
            koinon_settlement::EscrowState::Released => "Released",
            koinon_settlement::EscrowState::Refunded => "Refunded",
        };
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
                    &(escrow.price.raw() as i64),
                    &(escrow.platform_fee.raw() as i64),
                    &state_str,
                ],
            )
            .await?;
        Ok(())
    }

    /// Persist a streaming payment.
    pub async fn persist_stream(
        &self,
        stream: &koinon_settlement::StreamingPayment,
    ) -> Result<(), PersistenceError> {
        let client = self.pool.get().await?;
        let state_str = match stream.state {
            koinon_settlement::StreamState::Active => "Active",
            koinon_settlement::StreamState::Paused => "Paused",
            koinon_settlement::StreamState::Terminated => "Terminated",
        };
        client
            .execute(
                "INSERT INTO koinon_streams (id, payer_id, payee_id, rate_per_second_raw, max_total_raw, total_streamed_raw, state)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (id) DO UPDATE SET total_streamed_raw = $6, state = $7",
                &[
                    &stream.id,
                    &stream.payer_id,
                    &stream.payee_id,
                    &(stream.rate_per_second.raw() as i64),
                    &(stream.max_total.raw() as i64),
                    &(stream.total_streamed.raw() as i64),
                    &state_str,
                ],
            )
            .await?;
        Ok(())
    }

    /// Load all accounts from the database into an in-memory map.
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

    /// Load all transactions from the database.
    pub async fn load_transactions(&self) -> Result<Vec<Transaction>, PersistenceError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id, kind, from_account, to_account, amount_raw, mandate_id, parent_tx_id, nonce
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
            let parent_tx_id: Option<Uuid> = row.get(6);
            let parent_ids = parent_tx_id.map(|id| vec![id]).unwrap_or_default();
            txns.push(Transaction::new(
                kind,
                row.get(2),  // from_account
                row.get(3),  // to_account
                Koin::from_raw(amount_raw as i128),
                row.get(5),  // mandate_id
                parent_ids,
                nonce_raw as u64,
            ));
        }
        Ok(txns)
    }

    /// Get a reference to the underlying connection pool.
    pub fn pool(&self) -> &Pool {
        &self.pool
    }
}
