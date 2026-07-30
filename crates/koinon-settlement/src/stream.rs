use chrono::{DateTime, Utc};
use koinon_core::koin::Koin;
use koinon_core::transaction::{Transaction, TransactionKind};
use koinon_ledger::Ledger;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Streaming payment type — continuous micropayment flow.
///
/// Invariants:
///   total_streamed(t) == rate_per_second * elapsed_seconds
///   balance_decrement == total_streamed since last checkpoint
///   sum(all_balances) == constant (conservation)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamState {
    /// Stream is active, funds flowing.
    Active,
    /// Stream paused by either party.
    Paused,
    /// Stream terminated, final settlement done.
    Terminated,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamingPayment {
    pub id: Uuid,
    pub payer_id: Uuid,
    pub payee_id: Uuid,
    pub rate_per_second: Koin,
    pub max_total: Koin,
    pub total_streamed: Koin,
    pub state: StreamState,
    pub started_at: DateTime<Utc>,
    pub last_checkpoint: DateTime<Utc>,
    pub terminated_at: Option<DateTime<Utc>>,
}

impl StreamingPayment {
    pub fn new(
        payer_id: Uuid,
        payee_id: Uuid,
        rate_per_second: Koin,
        max_total: Koin,
    ) -> Result<Self, crate::invariant::SettlementError> {
        if rate_per_second.is_negative() || rate_per_second.is_zero() {
            return Err(crate::invariant::SettlementError::InvalidStream(
                "rate must be positive".into(),
            ));
        }
        if max_total.is_negative() || max_total.is_zero() {
            return Err(crate::invariant::SettlementError::InvalidStream(
                "max_total must be positive".into(),
            ));
        }
        let now = Utc::now();
        Ok(Self {
            id: Uuid::new_v4(),
            payer_id,
            payee_id,
            rate_per_second,
            max_total,
            total_streamed: Koin::ZERO,
            state: StreamState::Active,
            started_at: now,
            last_checkpoint: now,
            terminated_at: None,
        })
    }

    /// Calculate how much should be streamed since last checkpoint.
    /// Returns the amount to transfer (may be zero if at max or paused).
    pub fn amount_since_checkpoint(&self, now: DateTime<Utc>) -> Koin {
        if self.state != StreamState::Active {
            return Koin::ZERO;
        }

        let elapsed_secs = (now - self.last_checkpoint).num_seconds() as i128;
        if elapsed_secs <= 0 {
            return Koin::ZERO;
        }

        // rate_per_second * elapsed_secs in nano-Koin, with overflow protection
        let raw_rate = self.rate_per_second.raw();
        let stream_amount = match raw_rate.checked_mul(elapsed_secs) {
            Some(raw) => Koin::from_raw(raw),
            None => self.max_total, // overflow => cap at max
        };

        // Cap at max_total
        let remaining = self
            .max_total
            .checked_sub(self.total_streamed)
            .unwrap_or(Koin::ZERO); // ZERO is correct when total_streamed >= max_total
        if stream_amount > remaining {
            remaining
        } else {
            stream_amount
        }
    }

    /// Checkpoint: record the streamed amount and update state.
    /// Returns the amount transferred (may be zero).
    pub fn checkpoint(
        &mut self,
        now: DateTime<Utc>,
    ) -> Result<Koin, crate::invariant::SettlementError> {
        let amount = self.amount_since_checkpoint(now);
        if amount.is_zero() {
            return Ok(Koin::ZERO);
        }

        self.total_streamed = self.total_streamed.checked_add(amount).unwrap_or(self.max_total);
        self.last_checkpoint = now;

        // Auto-terminate if we've hit the max
        if self.total_streamed >= self.max_total {
            self.state = StreamState::Terminated;
            self.terminated_at = Some(now);
        }

        Ok(amount)
    }

    /// Checkpoint and atomically transfer the streamed amount on the ledger.
    /// Verifies the conservation invariant after the transfer.
    pub fn checkpoint_and_transfer(
        &mut self,
        now: DateTime<Utc>,
        ledger: &mut Ledger,
        nonces: &mut std::collections::HashMap<Uuid, u64>,
    ) -> Result<Koin, crate::invariant::SettlementError> {
        let amount = self.amount_since_checkpoint(now);
        if amount.is_zero() {
            return Ok(Koin::ZERO);
        }

        let pre_total = crate::invariant::total_balances(ledger);

        // Transfer from payer to payee
        let nonce = nonces.entry(self.payer_id).or_insert(0);
        *nonce += 1;
        let tx = Transaction::new(
            TransactionKind::Stream,
            self.payer_id,
            self.payee_id,
            amount,
            None,
            vec![],
            *nonce,
        );
        ledger.append(tx).map_err(|e| {
            crate::invariant::SettlementError::LedgerError(e.to_string())
        })?;

        let post_total = crate::invariant::total_balances(ledger);
        if pre_total != post_total {
            return Err(crate::invariant::SettlementError::ConservationViolation {
                expected: pre_total,
                actual: post_total,
            });
        }

        self.total_streamed = self.total_streamed.checked_add(amount).unwrap_or(self.max_total);
        self.last_checkpoint = now;

        if self.total_streamed >= self.max_total {
            self.state = StreamState::Terminated;
            self.terminated_at = Some(now);
        }

        Ok(amount)
    }

    /// Pause the stream.
    pub fn pause(&mut self) -> Result<(), crate::invariant::SettlementError> {
        if self.state != StreamState::Active {
            return Err(crate::invariant::SettlementError::InvalidStream(
                "stream is not active".into(),
            ));
        }
        self.state = StreamState::Paused;
        Ok(())
    }

    /// Resume a paused stream. Resets `last_checkpoint` to `now` so that paused
    /// time does not accrue — the payee receives the rate only for active duration.
    pub fn resume(&mut self, now: DateTime<Utc>) -> Result<(), crate::invariant::SettlementError> {
        if self.state != StreamState::Paused {
            return Err(crate::invariant::SettlementError::InvalidStream(
                "stream is not paused".into(),
            ));
        }
        self.state = StreamState::Active;
        self.last_checkpoint = now;
        Ok(())
    }

    /// Terminate the stream early.
    pub fn terminate(
        &mut self,
        now: DateTime<Utc>,
    ) -> Result<(), crate::invariant::SettlementError> {
        if self.state == StreamState::Terminated {
            return Err(crate::invariant::SettlementError::InvalidStream(
                "stream is already terminated".into(),
            ));
        }
        self.state = StreamState::Terminated;
        self.terminated_at = Some(now);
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
    fn stream_active_checkpoint() {
        let mut stream = StreamingPayment::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            koin("0.01"), // 10000 nano-Koin per second
            koin("1.00"),
        )
        .unwrap();

        // Simulate 60 seconds elapsed
        let later = stream.started_at + chrono::Duration::seconds(60);
        let amount = stream.amount_since_checkpoint(later);
        assert_eq!(amount, koin("0.60"));

        stream.checkpoint(later).unwrap();
        assert_eq!(stream.total_streamed, koin("0.60"));
    }

    #[test]
    fn stream_auto_terminates_at_max() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("5.00"))
                .unwrap();

        // 10 seconds at 1.00/sec = 10.00, but max is 5.00
        let later = stream.started_at + chrono::Duration::seconds(10);
        let amount = stream.checkpoint(later).unwrap();
        assert_eq!(amount, koin("5.00"));
        assert_eq!(stream.state, StreamState::Terminated);
    }

    #[test]
    fn zero_rate_fails() {
        let result =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), Koin::ZERO, koin("1.00"));
        assert!(result.is_err());
    }

    #[test]
    fn zero_max_fails() {
        let result =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("0.01"), Koin::ZERO);
        assert!(result.is_err());
    }

    #[test]
    fn negative_rate_fails() {
        let result = StreamingPayment::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Koin::from_raw(-100),
            koin("1.00"),
        );
        assert!(result.is_err());
    }

    #[test]
    fn checkpoint_same_time_returns_zero() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("10.00"))
                .unwrap();
        let amount = stream.checkpoint(stream.started_at).unwrap();
        assert_eq!(amount, Koin::ZERO);
    }

    #[test]
    fn pause_prevents_checkpoint() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("10.00"))
                .unwrap();
        stream.pause().unwrap();
        let later = stream.started_at + chrono::Duration::seconds(60);
        let amount = stream.amount_since_checkpoint(later);
        assert_eq!(amount, Koin::ZERO);
    }

    #[test]
    fn resume_allows_checkpoint() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("100.00"))
                .unwrap();
        stream.pause().unwrap();
        let resume_time = stream.started_at + chrono::Duration::seconds(10);
        stream.resume(resume_time).unwrap();
        let later = resume_time + chrono::Duration::seconds(5);
        let amount = stream.amount_since_checkpoint(later);
        assert_eq!(amount, koin("5.00"));
    }

    #[test]
    fn terminate_sets_state() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("100.00"))
                .unwrap();
        let now = stream.started_at + chrono::Duration::seconds(1);
        stream.terminate(now).unwrap();
        assert_eq!(stream.state, StreamState::Terminated);
        assert!(stream.terminated_at.is_some());
    }

    #[test]
    fn terminate_already_terminated_fails() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("100.00"))
                .unwrap();
        let now = stream.started_at + chrono::Duration::seconds(1);
        stream.terminate(now).unwrap();
        let result = stream.terminate(now);
        assert!(result.is_err());
    }

    #[test]
    fn pause_active_stream_fails() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("100.00"))
                .unwrap();
        let result = stream.pause();
        assert!(result.is_ok());
        // Pausing again should fail
        let result = stream.pause();
        assert!(result.is_err());
    }

    #[test]
    fn resume_active_stream_fails() {
        let mut stream =
            StreamingPayment::new(Uuid::new_v4(), Uuid::new_v4(), koin("1.00"), koin("100.00"))
                .unwrap();
        let result = stream.resume(stream.started_at);
        assert!(result.is_err());
    }
}
