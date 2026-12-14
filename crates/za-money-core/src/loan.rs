use serde::{Deserialize, Serialize};

use crate::error::MoneyError;
use crate::zar::{div_round_half_even_i128, ZarCents};

/// Monthly basis-point denominator (`12 months * 10,000 bps = 120,000`).
const MONTHLY_BPS_DENOM: i128 = 120_000;

/// Input specification for a vehicle or home loan with optional balloon/residual payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanSpec {
    /// Principal amount borrowed in ZAR cents.
    pub principal: ZarCents,
    /// Annual nominal interest rate in basis points (e.g. `1175` = 11.75% Prime).
    pub annual_rate_bps: i64,
    /// Repayment term in months (e.g. 60, 72, 240, 360).
    pub term_months: u32,
    /// Optional final balloon / residual balance due at the end of `term_months`.
    pub balloon: ZarCents,
}

/// Single monthly entry in an amortisation schedule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmortisationRow {
    /// 1-based month number.
    pub month: u32,
    /// Opening principal balance before this month's interest and payment.
    pub opening_balance: ZarCents,
    /// Interest accrued during this month (exact Banker's rounded cents).
    pub interest: ZarCents,
    /// Principal reduction applied during this month.
    pub principal_paid: ZarCents,
    /// Monthly instalment paid (excluding final balloon settlement).
    pub instalment: ZarCents,
    /// Closing principal balance after this month's instalment.
    pub closing_balance: ZarCents,
}

/// Complete amortisation schedule and summary totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmortisationSchedule {
    /// Loan specification used.
    pub spec: LoanSpec,
    /// Standard recurring monthly instalment (months `1..term_months`).
    pub monthly_instalment: ZarCents,
    /// Final month's instalment (may differ by a few cents to land exactly on `balloon`).
    pub final_instalment: ZarCents,
    /// Balloon / residual lump sum due at the end of the term.
    pub balloon_due: ZarCents,
    /// Sum of all interest charged across the term.
    pub total_interest: ZarCents,
    /// Total cash repaid across all instalments plus balloon settlement.
    pub total_repayment: ZarCents,
    /// Month-by-month amortisation rows.
    pub rows: Vec<AmortisationRow>,
}

/// Single scenario in a Prime +/- delta bps residual stress test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanStressScenario {
    /// Rate delta applied to base rate in basis points (e.g. `-100`, `0`, `+200`).
    pub delta_bps: i64,
    /// Effective annual interest rate in basis points.
    pub effective_rate_bps: i64,
    /// Standard monthly instalment at this rate.
    pub monthly_instalment: ZarCents,
    /// Difference in monthly instalment compared to the `0 bps` base scenario.
    pub monthly_delta_vs_base: ZarCents,
    /// Total interest paid over the full term.
    pub total_interest: ZarCents,
    /// Total repayment including balloon residual.
    pub total_repayment: ZarCents,
    /// Balloon residual due at end of term.
    pub balloon_due: ZarCents,
}

fn validate_spec(spec: LoanSpec) -> Result<(), MoneyError> {
    if spec.principal.cents() <= 0 {
        return Err(MoneyError::InvalidInput(
            "principal must be strictly positive".to_string(),
        ));
    }
    if spec.term_months == 0 {
        return Err(MoneyError::InvalidInput(
            "term_months must be at least 1".to_string(),
        ));
    }
    if spec.annual_rate_bps < 0 {
        return Err(MoneyError::InvalidRate(
            "annual_rate_bps cannot be negative".to_string(),
        ));
    }
    if spec.balloon.is_negative() {
        return Err(MoneyError::InvalidInput(
            "balloon cannot be negative".to_string(),
        ));
    }
    if spec.balloon >= spec.principal {
        return Err(MoneyError::InvalidInput(
            "balloon must be strictly less than principal".to_string(),
        ));
    }
    Ok(())
}

/// Simulates `term_months` with a candidate monthly instalment `pmt` and returns
/// the ending balance in `i128` cents.
fn simulate_ending_balance(spec: LoanSpec, pmt: i128) -> Result<i128, MoneyError> {
    let mut balance = i128::from(spec.principal.cents());
    let rate = i128::from(spec.annual_rate_bps);
    for _ in 0..spec.term_months {
        let interest = i128::from(div_round_half_even_i128(
            balance.checked_mul(rate).ok_or(MoneyError::Overflow)?,
            MONTHLY_BPS_DENOM,
        )?);
        balance = balance
            .checked_add(interest)
            .and_then(|b| b.checked_sub(pmt))
            .ok_or(MoneyError::Overflow)?;
    }
    Ok(balance)
}

/// Computes an exact integer-cent amortisation schedule for a vehicle or home loan,
/// with optional balloon/residual payment.
///
/// Uses deterministic integer binary search (zero floating point) to find the exact
/// monthly instalment such that the schedule converges to `spec.balloon` at month `N`,
/// adjusting only the final month's instalment by any residual rounding cents.
pub fn build_amortisation_schedule(spec: LoanSpec) -> Result<AmortisationSchedule, MoneyError> {
    validate_spec(spec)?;

    let balloon_i128 = i128::from(spec.balloon.cents());
    let principal_i128 = i128::from(spec.principal.cents());
    let term_i128 = i128::from(spec.term_months);

    let monthly_pmt_i64 = if spec.annual_rate_bps == 0 {
        div_round_half_even_i128(principal_i128 - balloon_i128, term_i128)?
    } else {
        // Upper bound: paying off entire principal in 1 month + 1 month's interest + 100 cents margin.
        let first_month_interest = i128::from(div_round_half_even_i128(
            principal_i128
                .checked_mul(i128::from(spec.annual_rate_bps))
                .ok_or(MoneyError::Overflow)?,
            MONTHLY_BPS_DENOM,
        )?);
        let mut lo: i128 = first_month_interest;
        let mut hi: i128 = principal_i128
            .checked_add(first_month_interest)
            .and_then(|v| v.checked_add(100))
            .ok_or(MoneyError::Overflow)?;

        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let end_bal = simulate_ending_balance(spec, mid)?;
            if end_bal <= balloon_i128 {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        i64::try_from(lo).map_err(|_| MoneyError::Overflow)?
    };

    let monthly_instalment = ZarCents(monthly_pmt_i64);
    let mut rows =
        Vec::with_capacity(usize::try_from(spec.term_months).map_err(|_| MoneyError::Overflow)?);
    let mut balance = spec.principal;
    let mut total_interest = ZarCents::ZERO;
    let mut total_instalments = ZarCents::ZERO;
    let mut final_instalment = monthly_instalment;

    for month in 1..=spec.term_months {
        let opening_balance = balance;
        let interest = ZarCents(div_round_half_even_i128(
            i128::from(opening_balance.cents())
                .checked_mul(i128::from(spec.annual_rate_bps))
                .ok_or(MoneyError::Overflow)?,
            MONTHLY_BPS_DENOM,
        )?);

        let (instalment, principal_paid, closing_balance) = if month == spec.term_months {
            // Land exactly on the contracted balloon residual.
            let p_paid = opening_balance.checked_sub(spec.balloon)?;
            let inst = p_paid.checked_add(interest)?;
            final_instalment = inst;
            (inst, p_paid, spec.balloon)
        } else {
            let p_paid = monthly_instalment.checked_sub(interest)?;
            let next_bal = opening_balance.checked_sub(p_paid)?;
            (monthly_instalment, p_paid, next_bal)
        };

        total_interest = total_interest.checked_add(interest)?;
        total_instalments = total_instalments.checked_add(instalment)?;
        balance = closing_balance;

        rows.push(AmortisationRow {
            month,
            opening_balance,
            interest,
            principal_paid,
            instalment,
            closing_balance,
        });
    }

    let total_repayment = total_instalments.checked_add(spec.balloon)?;

    Ok(AmortisationSchedule {
        spec,
        monthly_instalment,
        final_instalment,
        balloon_due: spec.balloon,
        total_interest,
        total_repayment,
        rows,
    })
}

/// Runs Prime +/- `delta_bps` residual stress tests for a loan with optional balloon payment.
pub fn stress_test_loan(
    base_spec: LoanSpec,
    deltas_bps: &[i64],
) -> Result<Vec<LoanStressScenario>, MoneyError> {
    let base_sched = build_amortisation_schedule(base_spec)?;
    let mut out = Vec::with_capacity(deltas_bps.len());

    for &delta in deltas_bps {
        let effective_rate = base_spec
            .annual_rate_bps
            .checked_add(delta)
            .ok_or(MoneyError::Overflow)?;
        if effective_rate < 0 {
            return Err(MoneyError::InvalidRate(format!(
                "effective rate {effective_rate} bps cannot be negative"
            )));
        }
        let scenario_spec = LoanSpec {
            annual_rate_bps: effective_rate,
            ..base_spec
        };
        let sched = build_amortisation_schedule(scenario_spec)?;
        let monthly_delta = sched
            .monthly_instalment
            .checked_sub(base_sched.monthly_instalment)?;

        out.push(LoanStressScenario {
            delta_bps: delta,
            effective_rate_bps: effective_rate,
            monthly_instalment: sched.monthly_instalment,
            monthly_delta_vs_base: monthly_delta,
            total_interest: sched.total_interest,
            total_repayment: sched.total_repayment,
            balloon_due: sched.balloon_due,
        });
    }

    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn vehicle_loan_with_balloon_lands_exact() {
        // R 400,000 vehicle loan, 11.75% Prime, 72 months, 30% balloon (R 120,000)
        let spec = LoanSpec {
            principal: ZarCents(40_000_000),
            annual_rate_bps: 1_175,
            term_months: 72,
            balloon: ZarCents(12_000_000),
        };
        let sched = build_amortisation_schedule(spec).unwrap();
        assert_eq!(sched.rows.len(), 72);
        assert_eq!(
            sched.rows.last().unwrap().closing_balance,
            ZarCents(12_000_000)
        );
        // Total repayment == principal + total_interest
        assert_eq!(
            sched.total_repayment,
            spec.principal.checked_add(sched.total_interest).unwrap()
        );
        // Monthly instalment should be around R 6,620 - R 6,650 (662,000 - 665,000 cents)
        assert!(sched.monthly_instalment.cents() > 650_000);
        assert!(sched.monthly_instalment.cents() < 675_000);
    }

    #[test]
    fn home_loan_zero_balloon_20_years() {
        // R 1,500,000 home loan, 11.75%, 240 months, R 0 balloon
        let spec = LoanSpec {
            principal: ZarCents(150_000_000),
            annual_rate_bps: 1_175,
            term_months: 240,
            balloon: ZarCents::ZERO,
        };
        let sched = build_amortisation_schedule(spec).unwrap();
        assert_eq!(sched.rows.len(), 240);
        assert_eq!(sched.rows.last().unwrap().closing_balance, ZarCents::ZERO);
        assert_eq!(
            sched.total_repayment,
            spec.principal.checked_add(sched.total_interest).unwrap()
        );
    }

    #[test]
    fn stress_test_prime_deltas() {
        let spec = LoanSpec {
            principal: ZarCents(40_000_000),
            annual_rate_bps: 1_175,
            term_months: 72,
            balloon: ZarCents(12_000_000),
        };
        let scenarios = stress_test_loan(spec, &[-100, 0, 100, 200]).unwrap();
        assert_eq!(scenarios.len(), 4);
        assert!(scenarios[0].monthly_delta_vs_base.cents() < 0);
        assert_eq!(scenarios[1].monthly_delta_vs_base, ZarCents::ZERO);
        assert!(scenarios[2].monthly_delta_vs_base.cents() > 0);
        assert!(scenarios[3].monthly_instalment > scenarios[2].monthly_instalment);
    }
}
