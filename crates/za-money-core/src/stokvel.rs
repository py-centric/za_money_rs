use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::error::MoneyError;
use crate::zar::ZarCents;

/// Configuration for a South African rotational Stokvel group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StokvelConfig {
    /// Ordered list of unique member names (defines the rotational payout order).
    pub members: Vec<String>,
    /// Fixed monthly contribution per member in ZAR cents.
    pub monthly_contribution: ZarCents,
    /// Calendar year of cycle 1 (e.g. 2026).
    pub start_year: u16,
    /// Calendar month of cycle 1 (`1..=12`).
    pub start_month: u8,
}

/// Scheduled rotational payout slot for a single cycle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StokvelPayoutSlot {
    /// 1-based cycle index.
    pub cycle_index: usize,
    /// Calendar year of payout.
    pub year: u16,
    /// Calendar month of payout (`1..=12`).
    pub month: u8,
    /// Name of the member receiving the pooled payout.
    pub recipient: String,
    /// Pooled payout amount (`monthly_contribution * member_count`).
    pub payout_amount: ZarCents,
}

/// Recorded contribution entry in a Stokvel ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StokvelContribution {
    /// 1-based cycle index.
    pub cycle_index: usize,
    /// Member name.
    pub member: String,
    /// Amount contributed in ZAR cents.
    pub amount: ZarCents,
}

/// Per-member reconciliation status in a Stokvel ledger audit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberLedgerStatus {
    /// Member name.
    pub member: String,
    /// Expected cumulative contribution across `completed_cycles`.
    pub expected_cents: ZarCents,
    /// Actual cumulative contribution recorded in the ledger.
    pub actual_cents: ZarCents,
    /// Shortfall (`expected - actual` if underpaid, else `0`).
    pub arrears_cents: ZarCents,
    /// Credit (`actual - expected` if overpaid, else `0`).
    pub credit_cents: ZarCents,
}

/// Full Stokvel contribution ledger verification report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StokvelAuditReport {
    /// Number of completed cycles audited.
    pub completed_cycles: usize,
    /// Total expected pool across all members and completed cycles.
    pub total_expected: ZarCents,
    /// Total actual contributions recorded for registered members.
    pub total_collected: ZarCents,
    /// Total arrears across all members.
    pub total_arrears: ZarCents,
    /// Total credits / overpayments across all members.
    pub total_credits: ZarCents,
    /// Any ledger entries referencing names not in `config.members`.
    pub unknown_members: Vec<String>,
    /// Per-member reconciliation details.
    pub member_statuses: Vec<MemberLedgerStatus>,
    /// True if every member has zero arrears, zero unknown members, and `total_collected == total_expected`.
    pub is_balanced: bool,
}

fn validate_config(config: &StokvelConfig) -> Result<(), MoneyError> {
    if config.members.is_empty() {
        return Err(MoneyError::InvalidInput(
            "stokvel must have at least one member".to_string(),
        ));
    }
    if config.monthly_contribution.cents() <= 0 {
        return Err(MoneyError::InvalidInput(
            "monthly_contribution must be strictly positive".to_string(),
        ));
    }
    if !(1..=12).contains(&config.start_month) {
        return Err(MoneyError::InvalidInput(
            "start_month must be in 1..=12".to_string(),
        ));
    }
    let mut seen = BTreeSet::new();
    for m in &config.members {
        if m.trim().is_empty() {
            return Err(MoneyError::InvalidInput(
                "member name cannot be empty".to_string(),
            ));
        }
        if !seen.insert(m.as_str()) {
            return Err(MoneyError::InvalidInput(format!(
                "duplicate member name: {m}"
            )));
        }
    }
    Ok(())
}

/// Generates the rotational payout schedule for one full rotation (`config.members.len()` cycles).
pub fn generate_stokvel_schedule(
    config: &StokvelConfig,
) -> Result<Vec<StokvelPayoutSlot>, MoneyError> {
    validate_config(config)?;

    let member_count = i64::try_from(config.members.len()).map_err(|_| MoneyError::Overflow)?;
    let payout_amount = config.monthly_contribution.checked_mul_int(member_count)?;

    let mut schedule = Vec::with_capacity(config.members.len());
    for (idx, recipient) in config.members.iter().enumerate() {
        let total_months = u32::from(config.start_month - 1)
            .checked_add(u32::try_from(idx).map_err(|_| MoneyError::Overflow)?)
            .ok_or(MoneyError::Overflow)?;
        let year_offset = u16::try_from(total_months / 12).map_err(|_| MoneyError::Overflow)?;
        let year = config
            .start_year
            .checked_add(year_offset)
            .ok_or(MoneyError::Overflow)?;
        let month = u8::try_from((total_months % 12) + 1).map_err(|_| MoneyError::Overflow)?;

        schedule.push(StokvelPayoutSlot {
            cycle_index: idx + 1,
            year,
            month,
            recipient: recipient.clone(),
            payout_amount,
        });
    }

    Ok(schedule)
}

/// Audits recorded contributions against expected Stokvel ledger totals for `completed_cycles`.
pub fn verify_stokvel_ledger(
    config: &StokvelConfig,
    completed_cycles: usize,
    entries: &[StokvelContribution],
) -> Result<StokvelAuditReport, MoneyError> {
    validate_config(config)?;

    let cycles_i64 = i64::try_from(completed_cycles).map_err(|_| MoneyError::Overflow)?;
    let expected_per_member = config.monthly_contribution.checked_mul_int(cycles_i64)?;
    let member_count_i64 = i64::try_from(config.members.len()).map_err(|_| MoneyError::Overflow)?;
    let total_expected = expected_per_member.checked_mul_int(member_count_i64)?;

    let mut totals: BTreeMap<&str, ZarCents> = config
        .members
        .iter()
        .map(|m| (m.as_str(), ZarCents::ZERO))
        .collect();
    let mut unknown_set: BTreeSet<String> = BTreeSet::new();

    for entry in entries {
        if entry.amount.is_negative() {
            return Err(MoneyError::InvalidInput(
                "contribution amount cannot be negative".to_string(),
            ));
        }
        if entry.cycle_index == 0 {
            return Err(MoneyError::InvalidInput(
                "cycle_index must be 1-based".to_string(),
            ));
        }
        if let Some(acc) = totals.get_mut(entry.member.as_str()) {
            *acc = acc.checked_add(entry.amount)?;
        } else {
            unknown_set.insert(entry.member.clone());
        }
    }

    let mut total_collected = ZarCents::ZERO;
    let mut total_arrears = ZarCents::ZERO;
    let mut total_credits = ZarCents::ZERO;
    let mut member_statuses = Vec::with_capacity(config.members.len());

    for member in &config.members {
        let actual = totals
            .get(member.as_str())
            .copied()
            .unwrap_or(ZarCents::ZERO);
        total_collected = total_collected.checked_add(actual)?;

        let (arrears, credit) = if actual < expected_per_member {
            (expected_per_member.checked_sub(actual)?, ZarCents::ZERO)
        } else if actual > expected_per_member {
            (ZarCents::ZERO, actual.checked_sub(expected_per_member)?)
        } else {
            (ZarCents::ZERO, ZarCents::ZERO)
        };

        total_arrears = total_arrears.checked_add(arrears)?;
        total_credits = total_credits.checked_add(credit)?;

        member_statuses.push(MemberLedgerStatus {
            member: member.clone(),
            expected_cents: expected_per_member,
            actual_cents: actual,
            arrears_cents: arrears,
            credit_cents: credit,
        });
    }

    let unknown_members: Vec<String> = unknown_set.into_iter().collect();
    let is_balanced = unknown_members.is_empty()
        && total_arrears == ZarCents::ZERO
        && total_credits == ZarCents::ZERO
        && total_collected == total_expected;

    Ok(StokvelAuditReport {
        completed_cycles,
        total_expected,
        total_collected,
        total_arrears,
        total_credits,
        unknown_members,
        member_statuses,
        is_balanced,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn rotational_schedule_wraps_year() {
        let cfg = StokvelConfig {
            members: vec!["Thabo".into(), "Naledi".into(), "Sipho".into()],
            monthly_contribution: ZarCents(100_000),
            start_year: 2026,
            start_month: 11,
        };
        let sched = generate_stokvel_schedule(&cfg).unwrap();
        assert_eq!(sched.len(), 3);
        assert_eq!(
            (sched[0].year, sched[0].month, sched[0].payout_amount),
            (2026, 11, ZarCents(300_000))
        );
        assert_eq!((sched[1].year, sched[1].month), (2026, 12));
        assert_eq!((sched[2].year, sched[2].month), (2027, 1));
    }

    #[test]
    fn ledger_detects_arrears_and_balanced_state() {
        let cfg = StokvelConfig {
            members: vec!["Thabo".into(), "Naledi".into()],
            monthly_contribution: ZarCents(50_000),
            start_year: 2026,
            start_month: 1,
        };
        let entries = vec![
            StokvelContribution {
                cycle_index: 1,
                member: "Thabo".into(),
                amount: ZarCents(50_000),
            },
            StokvelContribution {
                cycle_index: 1,
                member: "Naledi".into(),
                amount: ZarCents(30_000),
            },
        ];
        let report = verify_stokvel_ledger(&cfg, 1, &entries).unwrap();
        assert!(!report.is_balanced);
        assert_eq!(report.total_arrears, ZarCents(20_000));
        assert_eq!(report.total_collected, ZarCents(80_000));
    }

    #[test]
    fn stokvel_validation_credits_and_unknown_members() {
        let valid_cfg = StokvelConfig {
            members: vec!["Thabo".into(), "Naledi".into()],
            monthly_contribution: ZarCents(50_000),
            start_year: 2026,
            start_month: 1,
        };

        // Config validation errors
        assert!(generate_stokvel_schedule(&StokvelConfig {
            members: vec![],
            ..valid_cfg.clone()
        })
        .is_err());
        assert!(generate_stokvel_schedule(&StokvelConfig {
            monthly_contribution: ZarCents(0),
            ..valid_cfg.clone()
        })
        .is_err());
        assert!(generate_stokvel_schedule(&StokvelConfig {
            start_month: 13,
            ..valid_cfg.clone()
        })
        .is_err());
        assert!(generate_stokvel_schedule(&StokvelConfig {
            members: vec!["  ".into()],
            ..valid_cfg.clone()
        })
        .is_err());
        assert!(generate_stokvel_schedule(&StokvelConfig {
            members: vec!["Thabo".into(), "Thabo".into()],
            ..valid_cfg.clone()
        })
        .is_err());

        // Entry validation errors
        assert!(verify_stokvel_ledger(
            &valid_cfg,
            1,
            &[StokvelContribution {
                cycle_index: 1,
                member: "Thabo".into(),
                amount: ZarCents(-100),
            }]
        )
        .is_err());
        assert!(verify_stokvel_ledger(
            &valid_cfg,
            1,
            &[StokvelContribution {
                cycle_index: 0,
                member: "Thabo".into(),
                amount: ZarCents(50_000),
            }]
        )
        .is_err());

        // Overpayment credit and unknown member tracking
        let report = verify_stokvel_ledger(
            &valid_cfg,
            1,
            &[
                StokvelContribution {
                    cycle_index: 1,
                    member: "Thabo".into(),
                    amount: ZarCents(60_000),
                },
                StokvelContribution {
                    cycle_index: 1,
                    member: "Naledi".into(),
                    amount: ZarCents(50_000),
                },
                StokvelContribution {
                    cycle_index: 1,
                    member: "Ghost".into(),
                    amount: ZarCents(10_000),
                },
            ],
        )
        .unwrap();
        assert!(!report.is_balanced);
        assert_eq!(report.total_credits, ZarCents(10_000));
        assert_eq!(report.unknown_members, vec!["Ghost".to_string()]);

        // Balanced state
        let balanced = verify_stokvel_ledger(
            &valid_cfg,
            1,
            &[
                StokvelContribution {
                    cycle_index: 1,
                    member: "Thabo".into(),
                    amount: ZarCents(50_000),
                },
                StokvelContribution {
                    cycle_index: 1,
                    member: "Naledi".into(),
                    amount: ZarCents(50_000),
                },
            ],
        )
        .unwrap();
        assert!(balanced.is_balanced);
    }
}
