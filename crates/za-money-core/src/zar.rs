use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::MoneyError;

/// Basis points denominator (10,000 bps = 100%).
pub const BPS_SCALE: i128 = 10_000;

/// Exact integer minor-unit South African Rand representation (`[INV-ZAR-CENTS]`).
///
/// Stores amounts strictly as 64-bit signed integer cents (100 cents = R 1.00).
/// Never uses floating-point arithmetic.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct ZarCents(pub i64);

impl ZarCents {
    /// Zero Rand (`R 0.00`).
    pub const ZERO: Self = Self(0);

    /// Constructs `ZarCents` from raw integer cents.
    #[inline]
    pub const fn from_cents(cents: i64) -> Self {
        Self(cents)
    }

    /// Constructs `ZarCents` from whole Rands, checking for overflow.
    #[inline]
    pub fn from_rands(rands: i64) -> Result<Self, MoneyError> {
        rands.checked_mul(100).map(Self).ok_or(MoneyError::Overflow)
    }

    /// Returns the raw integer cents value.
    #[inline]
    pub const fn cents(self) -> i64 {
        self.0
    }

    /// Returns true if the amount is strictly negative.
    #[inline]
    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    /// Checked addition.
    #[inline]
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_add(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked subtraction.
    #[inline]
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        self.0
            .checked_sub(rhs.0)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Checked negation.
    #[inline]
    pub fn checked_neg(self) -> Result<Self, MoneyError> {
        self.0.checked_neg().map(Self).ok_or(MoneyError::Overflow)
    }

    /// Checked multiplication by an integer scalar.
    #[inline]
    pub fn checked_mul_int(self, factor: i64) -> Result<Self, MoneyError> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(MoneyError::Overflow)
    }

    /// Multiplies this amount by `bps` basis points (`10_000 bps = 100%`) using
    /// exact Banker's rounding (round half to even).
    #[inline]
    pub fn checked_mul_bps(self, bps: i64) -> Result<Self, MoneyError> {
        let num = i128::from(self.0) * i128::from(bps);
        div_round_half_even_i128(num, BPS_SCALE).map(Self)
    }

    /// Divides this amount by `divisor` using exact Banker's rounding (round half to even).
    #[inline]
    pub fn checked_div_round_half_even(self, divisor: i64) -> Result<Self, MoneyError> {
        if divisor == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        div_round_half_even_i128(i128::from(self.0), i128::from(divisor)).map(Self)
    }

    /// Penny-perfect split into `parts` equal shares, distributing any remainder cents
    /// across the first `|remainder|` shares so the sum equals `self` exactly.
    pub fn split_equal(self, parts: usize) -> Result<Vec<Self>, MoneyError> {
        if parts == 0 {
            return Err(MoneyError::DivisionByZero);
        }
        let parts_i64 = i64::try_from(parts).map_err(|_| MoneyError::Overflow)?;
        let base = self.0 / parts_i64;
        let rem = self.0 % parts_i64;
        let step = if rem >= 0 { 1i64 } else { -1i64 };
        let extra_count = usize::try_from(rem.unsigned_abs()).map_err(|_| MoneyError::Overflow)?;

        let mut out = Vec::with_capacity(parts);
        for idx in 0..parts {
            let share = if idx < extra_count {
                base.checked_add(step).ok_or(MoneyError::Overflow)?
            } else {
                base
            };
            out.push(Self(share));
        }
        Ok(out)
    }

    /// Formats the amount in South African ISO 4217 display style, e.g. `R 12,345.67`
    /// or `-R 12,345.67`.
    pub fn format_zar(self) -> String {
        let negative = self.0 < 0;
        let abs_cents = self.0.unsigned_abs();
        let whole = abs_cents / 100;
        let frac = abs_cents % 100;

        let whole_str = format_with_commas(whole);
        if negative {
            format!("-R {whole_str}.{frac:02}")
        } else {
            format!("R {whole_str}.{frac:02}")
        }
    }

    /// Parses a formatted ZAR string such as `R 12,345.67`, `-R 50.00`, `ZAR 100`, or `123.45`.
    pub fn parse_zar(input: &str) -> Result<Self, MoneyError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(MoneyError::ParseError("empty input".to_string()));
        }

        let (negative, rest) = if let Some(stripped) = trimmed.strip_prefix('-') {
            (true, stripped.trim())
        } else {
            (false, trimmed)
        };

        let rest = rest
            .strip_prefix("ZAR")
            .or_else(|| rest.strip_prefix("zar"))
            .or_else(|| rest.strip_prefix('R'))
            .or_else(|| rest.strip_prefix('r'))
            .unwrap_or(rest)
            .trim();

        let (negative, rest) = if !negative {
            if let Some(stripped) = rest.strip_prefix('-') {
                (true, stripped.trim())
            } else {
                (false, rest)
            }
        } else {
            (true, rest)
        };

        let cleaned: String = rest
            .chars()
            .filter(|c| *c != ',' && *c != '_' && *c != ' ')
            .collect();

        if cleaned.is_empty() {
            return Err(MoneyError::ParseError("no digits found".to_string()));
        }

        let mut parts = cleaned.split('.');
        let whole_part = parts
            .next()
            .ok_or_else(|| MoneyError::ParseError("missing whole part".to_string()))?;
        let frac_part = parts.next();
        if parts.next().is_some() {
            return Err(MoneyError::ParseError(
                "multiple decimal points".to_string(),
            ));
        }

        let whole: i128 = if whole_part.is_empty() {
            0
        } else {
            if !whole_part.chars().all(|c| c.is_ascii_digit()) {
                return Err(MoneyError::ParseError(format!(
                    "invalid whole digits: {whole_part}"
                )));
            }
            whole_part
                .parse::<i128>()
                .map_err(|_| MoneyError::Overflow)?
        };

        let frac: i128 = match frac_part {
            None => 0,
            Some("") => 0,
            Some(f) => {
                if !f.chars().all(|c| c.is_ascii_digit()) {
                    return Err(MoneyError::ParseError(format!(
                        "invalid fractional digits: {f}"
                    )));
                }
                match f.len() {
                    1 => f.parse::<i128>().map_err(|_| MoneyError::Overflow)? * 10,
                    2 => f.parse::<i128>().map_err(|_| MoneyError::Overflow)?,
                    _ => {
                        return Err(MoneyError::ParseError(
                            "more than 2 decimal places".to_string(),
                        ))
                    }
                }
            }
        };

        let total = whole
            .checked_mul(100)
            .and_then(|w| w.checked_add(frac))
            .ok_or(MoneyError::Overflow)?;
        let signed = if negative {
            total.checked_neg().ok_or(MoneyError::Overflow)?
        } else {
            total
        };
        let cents = i64::try_from(signed).map_err(|_| MoneyError::Overflow)?;
        Ok(Self(cents))
    }
}

impl fmt::Display for ZarCents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_zar())
    }
}

/// Exact integer division with Banker's rounding (round half to even).
///
/// Works for both positive and negative numerators and denominators using `i128` intermediates.
pub fn div_round_half_even_i128(numerator: i128, denominator: i128) -> Result<i64, MoneyError> {
    if denominator == 0 {
        return Err(MoneyError::DivisionByZero);
    }
    let (num, den) = if denominator < 0 {
        (
            numerator.checked_neg().ok_or(MoneyError::Overflow)?,
            denominator.checked_neg().ok_or(MoneyError::Overflow)?,
        )
    } else {
        (numerator, denominator)
    };

    let q = num / den;
    let r = num % den;
    let abs_r = r.unsigned_abs();
    let den_u = den.unsigned_abs();

    let twice_r = abs_r.checked_mul(2).ok_or(MoneyError::Overflow)?;
    let rounded = if twice_r > den_u {
        if num >= 0 {
            q.checked_add(1).ok_or(MoneyError::Overflow)?
        } else {
            q.checked_sub(1).ok_or(MoneyError::Overflow)?
        }
    } else if twice_r == den_u {
        if q % 2 != 0 {
            if num >= 0 {
                q.checked_add(1).ok_or(MoneyError::Overflow)?
            } else {
                q.checked_sub(1).ok_or(MoneyError::Overflow)?
            }
        } else {
            q
        }
    } else {
        q
    };

    i64::try_from(rounded).map_err(|_| MoneyError::Overflow)
}

fn format_with_commas(value: u64) -> String {
    let raw = value.to_string();
    let len = raw.len();
    if len <= 3 {
        return raw;
    }
    let mut out = String::with_capacity(len + len / 3);
    for (idx, ch) in raw.chars().enumerate() {
        if idx > 0 && (len - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn format_and_parse_zar() {
        assert_eq!(ZarCents(1_234_567).format_zar(), "R 12,345.67");
        assert_eq!(ZarCents(-1_234_567).format_zar(), "-R 12,345.67");
        assert_eq!(ZarCents(0).format_zar(), "R 0.00");
        assert_eq!(ZarCents(5).format_zar(), "R 0.05");

        assert_eq!(
            ZarCents::parse_zar("R 12,345.67").unwrap(),
            ZarCents(1_234_567)
        );
        assert_eq!(
            ZarCents::parse_zar("-R 12,345.67").unwrap(),
            ZarCents(-1_234_567)
        );
        assert_eq!(ZarCents::parse_zar("ZAR 50.5").unwrap(), ZarCents(5_050));
        assert_eq!(ZarCents::parse_zar("100").unwrap(), ZarCents(10_000));
        assert!(ZarCents::parse_zar("12.345").is_err());
    }

    #[test]
    fn bankers_rounding_half_to_even() {
        assert_eq!(div_round_half_even_i128(5, 2).unwrap(), 2);
        assert_eq!(div_round_half_even_i128(7, 2).unwrap(), 4);
        assert_eq!(div_round_half_even_i128(-5, 2).unwrap(), -2);
        assert_eq!(div_round_half_even_i128(-7, 2).unwrap(), -4);
        assert_eq!(ZarCents(100).checked_mul_bps(1500).unwrap(), ZarCents(15));
        assert_eq!(ZarCents(1).checked_mul_bps(5000).unwrap(), ZarCents(0));
        assert_eq!(ZarCents(3).checked_mul_bps(5000).unwrap(), ZarCents(2));
    }

    #[test]
    fn penny_perfect_split() {
        let shares = ZarCents(100).split_equal(3).unwrap();
        assert_eq!(shares, vec![ZarCents(34), ZarCents(33), ZarCents(33)]);
        let neg_shares = ZarCents(-100).split_equal(3).unwrap();
        assert_eq!(
            neg_shares,
            vec![ZarCents(-34), ZarCents(-33), ZarCents(-33)]
        );
    }

    #[test]
    fn overflow_and_zero_checks() {
        assert_eq!(
            ZarCents(i64::MAX).checked_add(ZarCents(1)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            ZarCents(i64::MIN).checked_sub(ZarCents(1)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(ZarCents(i64::MIN).checked_neg(), Err(MoneyError::Overflow));
        assert_eq!(ZarCents::from_rands(i64::MAX), Err(MoneyError::Overflow));
        assert_eq!(
            ZarCents(100).checked_div_round_half_even(0),
            Err(MoneyError::DivisionByZero)
        );
        assert_eq!(
            div_round_half_even_i128(10, 0),
            Err(MoneyError::DivisionByZero)
        );
        assert_eq!(
            ZarCents(100).split_equal(0),
            Err(MoneyError::DivisionByZero)
        );
    }

    #[test]
    fn constructors_arithmetic_display_and_parse_edges() {
        let a = ZarCents::from_rands(25).unwrap();
        assert_eq!(a, ZarCents::from_cents(2_500));
        assert_eq!(a.cents(), 2_500);
        assert!(!a.is_negative());
        assert_eq!(a.checked_neg().unwrap(), ZarCents(-2_500));
        assert!(a.checked_neg().unwrap().is_negative());
        assert_eq!(a.checked_div_round_half_even(2).unwrap(), ZarCents(1_250));
        assert_eq!(format!("{a}"), "R 25.00");

        // Negative denominator and half-away/even rounding
        assert_eq!(div_round_half_even_i128(5, -2).unwrap(), -2);
        assert_eq!(div_round_half_even_i128(7, -2).unwrap(), -4);
        assert_eq!(div_round_half_even_i128(-7, -2).unwrap(), 4);
        assert_eq!(div_round_half_even_i128(-8, 3).unwrap(), -3);

        // Parse variants and error paths
        assert_eq!(ZarCents::parse_zar("R -42.50").unwrap(), ZarCents(-4_250));
        assert_eq!(
            ZarCents::parse_zar("zar 1_000.").unwrap(),
            ZarCents(100_000)
        );
        assert_eq!(ZarCents::parse_zar(".75").unwrap(), ZarCents(75));
        assert!(ZarCents::parse_zar("").is_err());
        assert!(ZarCents::parse_zar("R ").is_err());
        assert!(ZarCents::parse_zar("1.2.3").is_err());
        assert!(ZarCents::parse_zar("12a.00").is_err());
        assert!(ZarCents::parse_zar("12.ab").is_err());
    }
}
