use serde::{Deserialize, Serialize};

use crate::error::MoneyError;
use crate::zar::{div_round_half_even_i128, ZarCents, BPS_SCALE};

/// SARS 2026/27 primary annual tax rebate (all natural persons): R 17,235.00.
pub const REBATE_PRIMARY_2026_27: ZarCents = ZarCents(1_723_500);
/// SARS 2026/27 secondary annual tax rebate (age 65 to 74): R 9,444.00.
pub const REBATE_SECONDARY_2026_27: ZarCents = ZarCents(944_400);
/// SARS 2026/27 tertiary annual tax rebate (age 75 and older): R 3,145.00.
pub const REBATE_TERTIARY_2026_27: ZarCents = ZarCents(314_500);

/// Monthly UIF remuneration ceiling: R 17,712.00 (1,771,200 cents).
pub const UIF_MONTHLY_CEILING: ZarCents = ZarCents(1_771_200);
/// UIF rate in basis points: 1.00% (100 bps) each for employee and employer.
pub const UIF_RATE_BPS: i64 = 100;

/// SDL rate in basis points: 1.00% (100 bps) employer levy.
pub const SDL_RATE_BPS: i64 = 100;
/// Annual payroll threshold above which SDL applies: R 500,000.00.
pub const SDL_ANNUAL_PAYROLL_THRESHOLD: ZarCents = ZarCents(50_000_000);

/// Single SARS individual income tax bracket (values in annual integer cents).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaxBracket {
    /// Lower threshold of the bracket in annual cents.
    pub lower_bound_cents: i64,
    /// Optional upper threshold of the bracket in annual cents (`None` for top bracket).
    pub upper_bound_cents: Option<i64>,
    /// Cumulative base tax at `lower_bound_cents` in annual cents.
    pub base_tax_cents: i64,
    /// Marginal rate in basis points (e.g. `1800` for 18%).
    pub marginal_rate_bps: i64,
}

/// Official SARS 2026/27 individual income tax brackets (annual ZAR cents).
pub const SARS_BRACKETS_2026_27: [TaxBracket; 7] = [
    TaxBracket {
        lower_bound_cents: 0,
        upper_bound_cents: Some(23_710_000),
        base_tax_cents: 0,
        marginal_rate_bps: 1_800,
    },
    TaxBracket {
        lower_bound_cents: 23_710_000,
        upper_bound_cents: Some(37_050_000),
        base_tax_cents: 4_267_800,
        marginal_rate_bps: 2_600,
    },
    TaxBracket {
        lower_bound_cents: 37_050_000,
        upper_bound_cents: Some(51_280_000),
        base_tax_cents: 7_736_200,
        marginal_rate_bps: 3_100,
    },
    TaxBracket {
        lower_bound_cents: 51_280_000,
        upper_bound_cents: Some(67_300_000),
        base_tax_cents: 12_147_500,
        marginal_rate_bps: 3_600,
    },
    TaxBracket {
        lower_bound_cents: 67_300_000,
        upper_bound_cents: Some(85_790_000),
        base_tax_cents: 17_914_700,
        marginal_rate_bps: 3_900,
    },
    TaxBracket {
        lower_bound_cents: 85_790_000,
        upper_bound_cents: Some(181_700_000),
        base_tax_cents: 25_125_800,
        marginal_rate_bps: 4_100,
    },
    TaxBracket {
        lower_bound_cents: 181_700_000,
        upper_bound_cents: None,
        base_tax_cents: 64_448_900,
        marginal_rate_bps: 4_500,
    },
];

/// Monthly payroll calculation summary for SARS 2026/27.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayeBreakdown {
    /// Monthly gross taxable remuneration.
    pub monthly_gross: ZarCents,
    /// Annualised taxable income (`monthly_gross * 12`).
    pub annual_taxable: ZarCents,
    /// Annual gross tax before rebates.
    pub annual_tax_before_rebates: ZarCents,
    /// Total annual rebates applied (primary + secondary + tertiary).
    pub annual_rebates: ZarCents,
    /// Net annual PAYE payable (floored at zero).
    pub annual_paye: ZarCents,
    /// Monthly PAYE deduction (Banker's rounded).
    pub monthly_paye: ZarCents,
    /// Monthly employee UIF deduction (1%, capped at R 177.12).
    pub monthly_uif_employee: ZarCents,
    /// Monthly employer UIF contribution (1%, capped at R 177.12).
    pub monthly_uif_employer: ZarCents,
    /// Monthly employer SDL contribution (1% if employer is SDL-liable).
    pub monthly_sdl_employer: ZarCents,
    /// Net monthly take-home pay (`monthly_gross - monthly_paye - monthly_uif_employee`).
    pub monthly_net_pay: ZarCents,
    /// Marginal tax rate in basis points.
    pub marginal_rate_bps: i64,
}

/// Computes total annual SARS 2026/27 rebate for a taxpayer of the given `age`.
pub fn annual_rebates_2026_27(age: u8) -> ZarCents {
    let mut total = REBATE_PRIMARY_2026_27.cents();
    if age >= 65 {
        total += REBATE_SECONDARY_2026_27.cents();
    }
    if age >= 75 {
        total += REBATE_TERTIARY_2026_27.cents();
    }
    ZarCents(total)
}

/// Computes monthly employee UIF contribution (1% of monthly gross, capped at R 177.12).
pub fn calculate_monthly_uif(monthly_gross: ZarCents) -> Result<ZarCents, MoneyError> {
    if monthly_gross.is_negative() {
        return Err(MoneyError::InvalidInput(
            "monthly gross cannot be negative".to_string(),
        ));
    }
    let capped = if monthly_gross > UIF_MONTHLY_CEILING {
        UIF_MONTHLY_CEILING
    } else {
        monthly_gross
    };
    capped.checked_mul_bps(UIF_RATE_BPS)
}

/// Computes monthly employer SDL contribution (1% of monthly leviable payroll when liable).
pub fn calculate_monthly_sdl(
    monthly_gross: ZarCents,
    employer_sdl_liable: bool,
) -> Result<ZarCents, MoneyError> {
    if monthly_gross.is_negative() {
        return Err(MoneyError::InvalidInput(
            "monthly gross cannot be negative".to_string(),
        ));
    }
    if !employer_sdl_liable {
        return Ok(ZarCents::ZERO);
    }
    monthly_gross.checked_mul_bps(SDL_RATE_BPS)
}

/// Calculates SARS 2026/27 individual PAYE, UIF, and SDL from monthly taxable remuneration.
pub fn calculate_paye_2026_27(
    monthly_gross: ZarCents,
    age: u8,
    employer_sdl_liable: bool,
) -> Result<PayeBreakdown, MoneyError> {
    if monthly_gross.is_negative() {
        return Err(MoneyError::InvalidInput(
            "monthly gross cannot be negative".to_string(),
        ));
    }

    let annual_taxable = monthly_gross.checked_mul_int(12)?;
    let annual_cents = annual_taxable.cents();

    let mut chosen = SARS_BRACKETS_2026_27[0];
    for bracket in SARS_BRACKETS_2026_27 {
        if annual_cents >= bracket.lower_bound_cents {
            chosen = bracket;
        }
    }

    let excess = i128::from(annual_cents) - i128::from(chosen.lower_bound_cents);
    let marginal_tax =
        div_round_half_even_i128(excess * i128::from(chosen.marginal_rate_bps), BPS_SCALE)?;
    let annual_tax_before_rebates =
        ZarCents(chosen.base_tax_cents).checked_add(ZarCents(marginal_tax))?;

    let annual_rebates = annual_rebates_2026_27(age);
    let annual_paye = if annual_tax_before_rebates > annual_rebates {
        annual_tax_before_rebates.checked_sub(annual_rebates)?
    } else {
        ZarCents::ZERO
    };

    let monthly_paye = annual_paye.checked_div_round_half_even(12)?;
    let monthly_uif = calculate_monthly_uif(monthly_gross)?;
    let monthly_sdl = calculate_monthly_sdl(monthly_gross, employer_sdl_liable)?;
    let monthly_net_pay = monthly_gross
        .checked_sub(monthly_paye)?
        .checked_sub(monthly_uif)?;

    Ok(PayeBreakdown {
        monthly_gross,
        annual_taxable,
        annual_tax_before_rebates,
        annual_rebates,
        annual_paye,
        monthly_paye,
        monthly_uif_employee: monthly_uif,
        monthly_uif_employer: monthly_uif,
        monthly_sdl_employer: monthly_sdl,
        monthly_net_pay,
        marginal_rate_bps: chosen.marginal_rate_bps,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn below_tax_threshold_pays_zero_paye() {
        // R 7,500/mo = R 90,000/yr (< R 95,750 threshold)
        let res = calculate_paye_2026_27(ZarCents(750_000), 30, true).unwrap();
        assert_eq!(res.annual_paye, ZarCents::ZERO);
        assert_eq!(res.monthly_paye, ZarCents::ZERO);
        assert_eq!(res.monthly_uif_employee, ZarCents(7_500));
        assert_eq!(res.monthly_sdl_employer, ZarCents(7_500));
        assert_eq!(res.monthly_net_pay, ZarCents(742_500));
    }

    #[test]
    fn mid_bracket_and_uif_cap() {
        // R 50,000/mo = R 600,000/yr (bracket 4: 121,475 + 36% of (600,000 - 512,800) = 152,867)
        // Minus primary rebate 17,235 = 135,632/yr -> 11,302.67/mo
        let res = calculate_paye_2026_27(ZarCents(5_000_000), 35, true).unwrap();
        assert_eq!(res.annual_tax_before_rebates, ZarCents(15_286_700));
        assert_eq!(res.annual_paye, ZarCents(13_563_200));
        assert_eq!(res.monthly_paye, ZarCents(1_130_267));
        assert_eq!(res.monthly_uif_employee, ZarCents(17_712)); // Capped at R 177.12
        assert_eq!(res.monthly_sdl_employer, ZarCents(50_000));
        assert_eq!(res.marginal_rate_bps, 3_600);
    }

    #[test]
    fn senior_rebates_applied() {
        let r65 = annual_rebates_2026_27(65);
        assert_eq!(r65, ZarCents(2_667_900));
        let r75 = annual_rebates_2026_27(75);
        assert_eq!(r75, ZarCents(2_982_400));
    }
}
