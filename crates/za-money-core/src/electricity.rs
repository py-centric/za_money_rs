use serde::{Deserialize, Serialize};

use crate::error::MoneyError;
use crate::vat::{add_vat, split_vat_inclusive, SA_VAT_RATE_BPS};
use crate::zar::{div_round_half_even_i128, ZarCents};

/// 3-block Inclining Block Tariff (IBT) configuration for Eskom / SA municipal prepaid electricity.
///
/// All energy quantities are stored as pure integer kWh tenths (`10 = 1.0 kWh`, `3500 = 350.0 kWh`)
/// and all rates as integer ZAR cents per full kWh (`225 = R 2.25/kWh`, excluding VAT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct IbtTariff {
    /// Upper cumulative limit of Block 1 in kWh tenths (e.g. `3500` = 350.0 kWh).
    pub block1_limit_kwh_tenths: u64,
    /// Upper cumulative limit of Block 2 in kWh tenths (e.g. `6000` = 600.0 kWh).
    pub block2_limit_kwh_tenths: u64,
    /// Block 1 rate in cents per whole kWh (excl. VAT).
    pub block1_rate_cents_per_kwh: i64,
    /// Block 2 rate in cents per whole kWh (excl. VAT).
    pub block2_rate_cents_per_kwh: i64,
    /// Block 3 rate in cents per whole kWh (excl. VAT).
    pub block3_rate_cents_per_kwh: i64,
}

impl Default for IbtTariff {
    /// Representative Eskom / municipal domestic 3-block IBT schedule (excl. VAT):
    /// - Block 1: `0.0 - 350.0 kWh` at `R 2.25/kWh`
    /// - Block 2: `350.1 - 600.0 kWh` at `R 2.85/kWh`
    /// - Block 3: `> 600.0 kWh` at `R 3.45/kWh`
    fn default() -> Self {
        Self {
            block1_limit_kwh_tenths: 3_500,
            block2_limit_kwh_tenths: 6_000,
            block1_rate_cents_per_kwh: 225,
            block2_rate_cents_per_kwh: 285,
            block3_rate_cents_per_kwh: 345,
        }
    }
}

/// Detailed prepaid electricity purchase breakdown across IBT Blocks 1, 2, and 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElectricityBreakdown {
    /// Units dispensed in Block 1 (kWh tenths).
    pub block1_kwh_tenths: u64,
    /// Units dispensed in Block 2 (kWh tenths).
    pub block2_kwh_tenths: u64,
    /// Units dispensed in Block 3 (kWh tenths).
    pub block3_kwh_tenths: u64,
    /// Total units dispensed (kWh tenths).
    pub total_kwh_tenths: u64,
    /// Cost of Block 1 units (excl. VAT).
    pub block1_cost_excl: ZarCents,
    /// Cost of Block 2 units (excl. VAT).
    pub block2_cost_excl: ZarCents,
    /// Cost of Block 3 units (excl. VAT).
    pub block3_cost_excl: ZarCents,
    /// Subtotal excluding VAT.
    pub subtotal_excl: ZarCents,
    /// VAT component (15% SA standard).
    pub vat_cents: ZarCents,
    /// Total cost including VAT.
    pub total_incl: ZarCents,
}

fn validate_tariff(tariff: IbtTariff) -> Result<(), MoneyError> {
    if tariff.block2_limit_kwh_tenths < tariff.block1_limit_kwh_tenths {
        return Err(MoneyError::InvalidInput(
            "block2_limit_kwh_tenths must be >= block1_limit_kwh_tenths".to_string(),
        ));
    }
    if tariff.block1_rate_cents_per_kwh <= 0
        || tariff.block2_rate_cents_per_kwh <= 0
        || tariff.block3_rate_cents_per_kwh <= 0
    {
        return Err(MoneyError::InvalidRate(
            "all IBT block rates must be strictly positive".to_string(),
        ));
    }
    Ok(())
}

/// Computes the exact cost (excl. and incl. 15% VAT) for purchasing `purchase_kwh_tenths`
/// given `prior_kwh_tenths` already consumed in the current calendar month.
pub fn calculate_electricity_cost(
    prior_kwh_tenths: u64,
    purchase_kwh_tenths: u64,
    tariff: IbtTariff,
    include_vat: bool,
) -> Result<ElectricityBreakdown, MoneyError> {
    validate_tariff(tariff)?;

    let mut remaining = purchase_kwh_tenths;
    let mut cursor = prior_kwh_tenths;

    let b1_cap = tariff.block1_limit_kwh_tenths.saturating_sub(cursor);
    let block1_kwh_tenths = remaining.min(b1_cap);
    remaining -= block1_kwh_tenths;
    cursor = cursor
        .checked_add(block1_kwh_tenths)
        .ok_or(MoneyError::Overflow)?;

    let b2_cap = tariff.block2_limit_kwh_tenths.saturating_sub(cursor);
    let block2_kwh_tenths = remaining.min(b2_cap);
    remaining -= block2_kwh_tenths;

    let block3_kwh_tenths = remaining;

    let block1_cost_excl = cost_for_tenths(block1_kwh_tenths, tariff.block1_rate_cents_per_kwh)?;
    let block2_cost_excl = cost_for_tenths(block2_kwh_tenths, tariff.block2_rate_cents_per_kwh)?;
    let block3_cost_excl = cost_for_tenths(block3_kwh_tenths, tariff.block3_rate_cents_per_kwh)?;

    let subtotal_excl = block1_cost_excl
        .checked_add(block2_cost_excl)?
        .checked_add(block3_cost_excl)?;

    let (vat_cents, total_incl) = if include_vat {
        let vb = add_vat(subtotal_excl, SA_VAT_RATE_BPS)?;
        (vb.vat_cents, vb.incl_cents)
    } else {
        (ZarCents::ZERO, subtotal_excl)
    };

    Ok(ElectricityBreakdown {
        block1_kwh_tenths,
        block2_kwh_tenths,
        block3_kwh_tenths,
        total_kwh_tenths: purchase_kwh_tenths,
        block1_cost_excl,
        block2_cost_excl,
        block3_cost_excl,
        subtotal_excl,
        vat_cents,
        total_incl,
    })
}

/// Computes exact prepaid electricity units (in kWh tenths) dispensed for a Rand purchase
/// `spend_incl_vat` given `prior_kwh_tenths` already purchased in the current calendar month.
pub fn calculate_prepaid_units(
    prior_kwh_tenths: u64,
    spend_incl_vat: ZarCents,
    tariff: IbtTariff,
    include_vat: bool,
) -> Result<ElectricityBreakdown, MoneyError> {
    validate_tariff(tariff)?;
    if spend_incl_vat.is_negative() {
        return Err(MoneyError::InvalidInput(
            "spend_incl_vat cannot be negative".to_string(),
        ));
    }

    let (mut budget_excl, vat_cents) = if include_vat {
        let vb = split_vat_inclusive(spend_incl_vat, SA_VAT_RATE_BPS)?;
        (vb.excl_cents.cents(), vb.vat_cents)
    } else {
        (spend_incl_vat.cents(), ZarCents::ZERO)
    };

    let mut cursor = prior_kwh_tenths;

    // Block 1
    let b1_cap = tariff.block1_limit_kwh_tenths.saturating_sub(cursor);
    let b1_max_tenths = max_tenths_for_budget(budget_excl, tariff.block1_rate_cents_per_kwh)?;
    let block1_kwh_tenths = b1_cap.min(b1_max_tenths);
    let block1_cost_excl = cost_for_tenths(block1_kwh_tenths, tariff.block1_rate_cents_per_kwh)?;
    budget_excl = budget_excl.saturating_sub(block1_cost_excl.cents());
    cursor = cursor
        .checked_add(block1_kwh_tenths)
        .ok_or(MoneyError::Overflow)?;

    // Block 2
    let b2_cap = tariff.block2_limit_kwh_tenths.saturating_sub(cursor);
    let b2_max_tenths = max_tenths_for_budget(budget_excl, tariff.block2_rate_cents_per_kwh)?;
    let block2_kwh_tenths = b2_cap.min(b2_max_tenths);
    let block2_cost_excl = cost_for_tenths(block2_kwh_tenths, tariff.block2_rate_cents_per_kwh)?;
    budget_excl = budget_excl.saturating_sub(block2_cost_excl.cents());

    // Block 3
    let block3_kwh_tenths = max_tenths_for_budget(budget_excl, tariff.block3_rate_cents_per_kwh)?;
    let block3_cost_excl = cost_for_tenths(block3_kwh_tenths, tariff.block3_rate_cents_per_kwh)?;

    let subtotal_excl = block1_cost_excl
        .checked_add(block2_cost_excl)?
        .checked_add(block3_cost_excl)?;
    let total_kwh_tenths = block1_kwh_tenths
        .checked_add(block2_kwh_tenths)
        .and_then(|v| v.checked_add(block3_kwh_tenths))
        .ok_or(MoneyError::Overflow)?;

    Ok(ElectricityBreakdown {
        block1_kwh_tenths,
        block2_kwh_tenths,
        block3_kwh_tenths,
        total_kwh_tenths,
        block1_cost_excl,
        block2_cost_excl,
        block3_cost_excl,
        subtotal_excl,
        vat_cents,
        total_incl: spend_incl_vat,
    })
}

fn cost_for_tenths(kwh_tenths: u64, rate_cents_per_kwh: i64) -> Result<ZarCents, MoneyError> {
    let num = i128::from(kwh_tenths)
        .checked_mul(i128::from(rate_cents_per_kwh))
        .ok_or(MoneyError::Overflow)?;
    div_round_half_even_i128(num, 10).map(ZarCents)
}

fn max_tenths_for_budget(budget_cents: i64, rate_cents_per_kwh: i64) -> Result<u64, MoneyError> {
    if budget_cents <= 0 {
        return Ok(0);
    }
    let num = i128::from(budget_cents)
        .checked_mul(10)
        .ok_or(MoneyError::Overflow)?;
    let tenths = num / i128::from(rate_cents_per_kwh);
    u64::try_from(tenths).map_err(|_| MoneyError::Overflow)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn crosses_all_three_ibt_blocks() {
        let tariff = IbtTariff::default();
        // Prior 300.0 kWh (3000 tenths), purchase 400.0 kWh (4000 tenths):
        // Block 1: 50.0 kWh (500 tenths) @ R2.25 = R 112.50 (11_250)
        // Block 2: 250.0 kWh (2500 tenths) @ R2.85 = R 712.50 (71_250)
        // Block 3: 100.0 kWh (1000 tenths) @ R3.45 = R 345.00 (34_500)
        // Subtotal excl = 117_000 (R 1,170.00), VAT 15% = 17_550, Total incl = 134_550
        let res = calculate_electricity_cost(3_000, 4_000, tariff, true).unwrap();
        assert_eq!(res.block1_kwh_tenths, 500);
        assert_eq!(res.block2_kwh_tenths, 2_500);
        assert_eq!(res.block3_kwh_tenths, 1_000);
        assert_eq!(res.subtotal_excl, ZarCents(117_000));
        assert_eq!(res.vat_cents, ZarCents(17_550));
        assert_eq!(res.total_incl, ZarCents(134_550));
    }

    #[test]
    fn prepaid_units_from_rand_spend() {
        let tariff = IbtTariff::default();
        // R 500.00 incl VAT = R 434.78 excl VAT -> 43478 * 10 / 225 = 1932 tenths (193.2 kWh)
        let res = calculate_prepaid_units(0, ZarCents(50_000), tariff, true).unwrap();
        assert_eq!(res.block1_kwh_tenths, 1_932);
        assert_eq!(res.block2_kwh_tenths, 0);
        assert_eq!(res.block3_kwh_tenths, 0);
        assert_eq!(res.total_kwh_tenths, 1_932);
    }
}
