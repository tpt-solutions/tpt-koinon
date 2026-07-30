use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// Number of decimal places: 1 Koin = 10^-6 USD.
pub const DECIMAL_PLACES: u32 = 6;

/// One whole unit (1.00 USD) expressed in Koins.
pub const KOIN_PER_UNIT: u64 = 10_u64.pow(DECIMAL_PLACES);

/// Nano-denominated value. 1 Koin = 0.000001 USD.
/// Stored as an arbitrary-precision integer — never a float.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Koin(i128);

impl Koin {
    pub const ZERO: Self = Self(0);

    /// Create from a whole-unit amount and fractional Koins.
    /// e.g. `Koin::from_parts(5, 300_000)` => 5.300000 USD
    ///
    /// # Panics
    /// Panics if fractional >= KOIN_PER_UNIT. Use `try_from_parts` for safe validation.
    pub fn from_parts(units: i64, fractional: u64) -> Self {
        assert!(
            fractional < KOIN_PER_UNIT,
            "fractional part {} exceeds maximum {}",
            fractional,
            KOIN_PER_UNIT
        );
        Self(units as i128 * KOIN_PER_UNIT as i128 + fractional as i128)
    }

    /// Fallible version of `from_parts` that returns an error instead of panicking.
    pub fn try_from_parts(units: i64, fractional: u64) -> Result<Self, ParseKoinError> {
        if fractional >= KOIN_PER_UNIT {
            return Err(ParseKoinError::TooManyDecimals);
        }
        Ok(Self(units as i128 * KOIN_PER_UNIT as i128 + fractional as i128))
    }

    /// Validate that the value is non-negative. Returns `Err` if negative.
    pub fn ensure_non_negative(self) -> Result<Self, &'static str> {
        if self.0 < 0 {
            Err("amount must not be negative")
        } else {
            Ok(self)
        }
    }

    /// Parse a decimal string like "5.30" into Koin.
    pub fn from_decimal(s: &str) -> Result<Self, ParseKoinError> {
        let parts: Vec<&str> = s.split('.').collect();
        match parts.len() {
            1 => {
                let units: i128 = parts[0]
                    .parse()
                    .map_err(|_| ParseKoinError::InvalidInteger)?;
                Ok(Self(units * KOIN_PER_UNIT as i128))
            }
            2 => {
                let units: i128 = parts[0]
                    .parse()
                    .map_err(|_| ParseKoinError::InvalidInteger)?;
                let frac_str = parts[1];
                if frac_str.len() > DECIMAL_PLACES as usize {
                    return Err(ParseKoinError::TooManyDecimals);
                }
                let padded = format!("{:0<width$}", frac_str, width = DECIMAL_PLACES as usize);
                let fractional: i128 = padded
                    .parse()
                    .map_err(|_| ParseKoinError::InvalidFraction)?;
                Ok(Self(units * KOIN_PER_UNIT as i128 + fractional))
            }
            _ => Err(ParseKoinError::InvalidFormat),
        }
    }

    /// The raw integer value in nano-Koin units.
    pub fn raw(self) -> i128 {
        self.0
    }

    /// Create from raw nano-Koin integer.
    pub fn from_raw(v: i128) -> Self {
        Self(v)
    }

    /// Convert to a human-readable decimal string.
    pub fn to_decimal_string(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        let units = abs / KOIN_PER_UNIT as u128;
        let frac = abs % KOIN_PER_UNIT as u128;
        format!("{}{}.{:06}", sign, units, frac)
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        self.0.checked_sub(other.0).map(Self)
    }
}

impl Add for Koin {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        Self(self.0.checked_add(rhs.0).expect("Koin addition overflow"))
    }
}

impl AddAssign for Koin {
    fn add_assign(&mut self, rhs: Self) {
        self.0 = self.0.checked_add(rhs.0).expect("Koin addition overflow");
    }
}

impl Sub for Koin {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        Self(self.0.checked_sub(rhs.0).expect("Koin subtraction underflow"))
    }
}

impl SubAssign for Koin {
    fn sub_assign(&mut self, rhs: Self) {
        self.0 = self.0.checked_sub(rhs.0).expect("Koin subtraction underflow");
    }
}

impl fmt::Display for Koin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} K", self.to_decimal_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseKoinError {
    InvalidFormat,
    InvalidInteger,
    InvalidFraction,
    TooManyDecimals,
}

impl fmt::Display for ParseKoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => write!(
                f,
                "invalid Koin format (expected 'integer' or 'integer.fractional')"
            ),
            Self::InvalidInteger => write!(f, "invalid integer part"),
            Self::InvalidFraction => write!(f, "invalid fractional part"),
            Self::TooManyDecimals => write!(f, "too many decimal places (max 6)"),
        }
    }
}

impl std::error::Error for ParseKoinError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero() {
        assert_eq!(Koin::ZERO, Koin(0));
        assert!(Koin::ZERO.is_zero());
    }

    #[test]
    fn from_parts() {
        let k = Koin::from_parts(1, 500_000);
        assert_eq!(k, Koin(1_500_000));
        assert_eq!(k.to_decimal_string(), "1.500000");
    }

    #[test]
    fn from_decimal_whole() {
        let k = Koin::from_decimal("42").unwrap();
        assert_eq!(k, Koin(42_000_000));
    }

    #[test]
    fn from_decimal_fractional() {
        let k = Koin::from_decimal("0.000003").unwrap();
        assert_eq!(k, Koin(3));
    }

    #[test]
    fn arithmetic() {
        let a = Koin::from_parts(10, 0);
        let b = Koin::from_parts(3, 500_000);
        assert_eq!(a + b, Koin::from_parts(13, 500_000));
        assert_eq!(a - b, Koin::from_parts(6, 500_000));
    }

    #[test]
    fn negative() {
        let k = Koin(-500);
        assert!(k.is_negative());
        assert_eq!(k.to_decimal_string(), "-0.000500");
    }
}
