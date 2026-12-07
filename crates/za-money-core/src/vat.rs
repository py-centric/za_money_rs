use serde::{Deserialize, Serialize};

use crate::error::MoneyError;
use crate::zar::{div_round_half_even_i128, ZarCents, BPS_SCALE};

/// Standard South African VAT rate in basis points (15.00% = 1,500 bps).
pub const SA_VAT_RATE_BPS: i64 = 1_500;

/// Exact breakdown of a South African VAT transaction in integer cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VatBreakdown {
    /// Amount excluding VAT.
    pub excl_cents: ZarCents,
    /// VAT component.
    pub vat_cents: ZarCents,
    /// Total amount including VAT (`excl_cents + vat_cents`).
    pub incl_cents: ZarCents,
    /// VAT rate applied in basis points (e.g. `1500` for 15%).
    pub rate_bps: i64,
}

/// Adds South African 15% VAT to a VAT-exclusive amount.
#[inline]
pub fn add_vat_15(excl: ZarCents) -> Result<VatBreakdown, MoneyError> {
    add_vat(excl, SA_VAT_RATE_BPS)
}

/// Splits a VAT-inclusive amount into exclusive + 15% VAT components.
#[inline]
pub fn split_vat_15_inclusive(incl: ZarCents) -> Result<VatBreakdown, MoneyError> {
    split_vat_inclusive(incl, SA_VAT_RATE_BPS)
}

/// Adds VAT at `rate_bps` basis points to an exclusive amount using Banker's rounding.
pub fn add_vat(excl: ZarCents, rate_bps: i64) -> Result<VatBreakdown, MoneyError> {
    if rate_bps < 0 {
        return Err(MoneyError::InvalidRate(
            "VAT rate cannot be negative".to_string(),
        ));
    }
    let vat = excl.checked_mul_bps(rate_bps)?;
    let incl = excl.checked_add(vat)?;
    Ok(VatBreakdown {
        excl_cents: excl,
        vat_cents: vat,
        incl_cents: incl,
        rate_bps,
    })
}

/// Splits a VAT-inclusive amount at `rate_bps` basis points into exact exclusive + VAT cents.
///
/// Guarantees `excl_cents + vat_cents == incl_cents`.
pub fn split_vat_inclusive(incl: ZarCents, rate_bps: i64) -> Result<VatBreakdown, MoneyError> {
    if rate_bps < 0 {
        return Err(MoneyError::InvalidRate(
            "VAT rate cannot be negative".to_string(),
        ));
    }
    let denom = BPS_SCALE + i128::from(rate_bps);
    let num = i128::from(incl.cents()) * BPS_SCALE;
    let excl = ZarCents(div_round_half_even_i128(num, denom)?);
    let vat = incl.checked_sub(excl)?;
    Ok(VatBreakdown {
        excl_cents: excl,
        vat_cents: vat,
        incl_cents: incl,
        rate_bps,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn vat_15_exclusive_and_inclusive_round_trip() {
        let added = add_vat_15(ZarCents(10_000)).unwrap();
        assert_eq!(added.excl_cents, ZarCents(10_000));
        assert_eq!(added.vat_cents, ZarCents(1_500));
        assert_eq!(added.incl_cents, ZarCents(11_500));

        let split = split_vat_15_inclusive(ZarCents(11_500)).unwrap();
        assert_eq!(split.excl_cents, ZarCents(10_000));
        assert_eq!(split.vat_cents, ZarCents(1_500));
        assert_eq!(split.incl_cents, ZarCents(11_500));
    }

    #[test]
    fn vat_inclusive_always_sums_to_total() {
        for cents in [1i64, 99, 100, 115, 999, 12_345, 999_999] {
            let b = split_vat_15_inclusive(ZarCents(cents)).unwrap();
            assert_eq!(b.excl_cents.checked_add(b.vat_cents).unwrap(), b.incl_cents);
        }
    }

    #[test]
    fn negative_rate_rejected() {
        assert!(add_vat(ZarCents(1_000), -100).is_err());
        assert!(split_vat_inclusive(ZarCents(1_000), -1).is_err());
    }
}
