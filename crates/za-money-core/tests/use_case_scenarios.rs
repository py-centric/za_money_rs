#![allow(clippy::unwrap_used, clippy::expect_used)]
use za_money_core::electricity::{calculate_electricity_cost, IbtTariff};
/// Production-grade use-case scenarios for `za-money-core`.
///
/// All calculations use exact 64-bit integer minor units (ZAR cents) with zero float drift.
/// Zero Unicode em-dashes or en-dashes in comments or output.
use za_money_core::error::MoneyError;
use za_money_core::loan::{build_amortisation_schedule, LoanSpec};
use za_money_core::paye::{calculate_monthly_sdl, calculate_monthly_uif, calculate_paye_2026_27};
use za_money_core::stokvel::{generate_stokvel_schedule, StokvelConfig};
use za_money_core::vat::{
    add_vat, add_vat_15, split_vat_15_inclusive, split_vat_inclusive, SA_VAT_RATE_BPS,
};
use za_money_core::zar::{div_round_half_even_i128, ZarCents};

// Helper: sum ZarCents iterator by summing cents manually (ZarCents lacks Sum impl).
fn sum_zarcents(shares: &[ZarCents]) -> ZarCents {
    let total: i64 = shares.iter().map(|z| z.cents()).sum();
    ZarCents(total)
}

/// AC1: Exact 64-bit integer ZAR cents arithmetic & formatting (`[INV-ZAR-CENTS]`, zero float drift).
#[test]
fn ac1_exact_64bit_integer_zars_cents_arithmetic_and_formatting() {
    // --- Addition preserves exact cents ---
    let a = ZarCents(123_456_789);
    let b = ZarCents(987_654_321);
    let sum = a.checked_add(b).unwrap();
    assert_eq!(sum, ZarCents(1_111_111_110));

    // --- Subtraction preserves exact cents ---
    let diff = b.checked_sub(a).unwrap();
    assert_eq!(diff, ZarCents(864_197_532));

    // --- Negation preserves exact cents ---
    let neg = a.checked_neg().unwrap();
    assert_eq!(neg, ZarCents(-123_456_789));

    // --- checked_mul_int preserves exact cents ---
    let scaled = a.checked_mul_int(3).unwrap();
    assert_eq!(scaled, ZarCents(370_370_367));

    // --- Format & parse round-trip (zero float drift) ---
    let original = ZarCents(1_234_567);
    let formatted = original.format_zar();
    assert_eq!(formatted, "R 12,345.67");
    let parsed = ZarCents::parse_zar(&formatted).unwrap();
    assert_eq!(parsed, original);

    // --- Zero formatting ---
    assert_eq!(ZarCents::ZERO.format_zar(), "R 0.00");

    // --- Small amount formatting ---
    assert_eq!(ZarCents(5).format_zar(), "R 0.05");

    // --- Round-trip with comma-formatted input ---
    let roundtrip = ZarCents::parse_zar("R 1,000.50").unwrap();
    assert_eq!(roundtrip, ZarCents(100_050));

    // --- Negative round-trip ---
    let neg_roundtrip = ZarCents::parse_zar("-R 99.99").unwrap();
    assert_eq!(neg_roundtrip, ZarCents(-9_999));
}

/// AC2: South African 15% VAT exclusive-to-inclusive and inclusive-to-exclusive
/// extraction with cent conservation (`excl_cents + vat_cents == incl_cents`).
#[test]
fn ac2_vat_15_exclusive_inclusive_cent_conservation() {
    // --- Exclusive -> Inclusive -> Exclusive round-trip ---
    let excl = ZarCents(25_000); // R 250.00
    let added = add_vat_15(excl).unwrap();
    assert_eq!(added.excl_cents, excl);
    assert_eq!(added.vat_cents, ZarCents(3_750)); // R 37.50
    assert_eq!(added.incl_cents, ZarCents(28_750)); // R 287.50

    // --- Inclusive -> Exclusive -> Inclusive round-trip ---
    let incl = added.incl_cents;
    let split = split_vat_15_inclusive(incl).unwrap();
    assert_eq!(split.excl_cents, excl);
    assert_eq!(split.vat_cents, added.vat_cents);
    assert_eq!(split.incl_cents, incl);

    // --- Cent conservation: excl + vat always equals incl ---
    for test_cents in [1, 99, 100, 115, 999, 1_234, 10_000, 100_000, 1_000_000] {
        let b = split_vat_15_inclusive(ZarCents(test_cents)).unwrap();
        let recomputed = b.excl_cents.checked_add(b.vat_cents).unwrap();
        assert_eq!(
            recomputed,
            b.incl_cents,
            "Cent conservation failed for {} cents: excl+vat={}, incl={}",
            test_cents,
            recomputed.cents(),
            b.incl_cents.cents()
        );
    }

    // --- add_vat rejects negative rate ---
    assert!(add_vat(ZarCents(1_000), -100).is_err());
    assert!(split_vat_inclusive(ZarCents(1_000), -1).is_err());
}

/// AC3: Realistic South African household SME calculation combining
/// SARS PAYE, loan amortisation, Stokvel contributions, and municipal electricity tariff.
#[test]
fn ac3_realistic_sa_household_sme_calculation() {
    // --- SARS PAYE calculation for R 35,000/mo gross, age 40, SDL liable ---
    let paye_res = calculate_paye_2026_27(ZarCents(3_500_000), 40, true).unwrap();
    assert!(paye_res.annual_paye > ZarCents::ZERO);
    assert!(paye_res.monthly_paye > ZarCents::ZERO);
    assert!(paye_res.monthly_net_pay < ZarCents(3_500_000));
    // Verify UIF is capped at R 177.12 (17_712 cents)
    assert_eq!(paye_res.monthly_uif_employee, ZarCents(17_712));
    // SDL at 1% of gross
    assert_eq!(paye_res.monthly_sdl_employer, ZarCents(35_000));

    // --- Home loan amortisation: R 1,500,000 principal, 11.75% (Prime), 240 months, R 0 balloon ---
    let loan_spec = LoanSpec {
        principal: ZarCents(150_000_000),
        annual_rate_bps: 1_175,
        term_months: 240,
        balloon: ZarCents::ZERO,
    };
    let schedule = build_amortisation_schedule(loan_spec).unwrap();
    assert_eq!(schedule.rows.len(), 240);
    assert_eq!(
        schedule.rows.last().unwrap().closing_balance,
        ZarCents::ZERO
    );
    // Total repayment = principal + total interest
    assert_eq!(
        schedule.total_repayment,
        loan_spec
            .principal
            .checked_add(schedule.total_interest)
            .unwrap()
    );
    // All closing balances should be non-negative
    assert!(schedule.rows.iter().all(|r| r.closing_balance.cents() >= 0));

    // --- Stokvel: 5 members, R 500/month contribution, starting Jan 2026 ---
    let stokvel_cfg = StokvelConfig {
        members: vec![
            "Ana".into(),
            "Bhekisisa".into(),
            "Chloe".into(),
            "Duduzile".into(),
            "Ebrahim".into(),
        ],
        monthly_contribution: ZarCents(500),
        start_year: 2026,
        start_month: 1,
    };
    let schedule = generate_stokvel_schedule(&stokvel_cfg).unwrap();
    assert_eq!(schedule.len(), 5);
    // Each payout = 5 * 500 = R 2,500
    for slot in &schedule {
        assert_eq!(slot.payout_amount, ZarCents(2_500));
    }

    // --- Municipal electricity (Eskom IBT) for prepaid purchase ---
    let tariff = IbtTariff::default(); // Block1: 350kWh@R2.25, Block2: 250kWh@R2.85, Block3: >600kWh@R3.45
                                       // Prior 200.0 kWh consumed, purchase 400.0 kWh incl 15% VAT
    let elec = calculate_electricity_cost(2_000, 4_000, tariff, true).unwrap();
    assert_eq!(elec.block1_kwh_tenths, 1_500); // 150.0 kWh in Block 1
    assert!(elec.block2_kwh_tenths > 0); // some in Block 2
                                         // Cost conservation: subtotal + VAT should be consistent
    let vat_check = add_vat(elec.subtotal_excl, SA_VAT_RATE_BPS).unwrap();
    assert_eq!(vat_check.incl_cents, elec.total_incl);
}

/// AC4: Multi-party split / milestone allocation preserving exact total cents
/// without rounding leakage (sum of shares == original total).
#[test]
fn ac4_multi_party_split_preserves_exact_total_cents() {
    // Split R 1,000,000 (100_000_000 cents) across 7 parties
    let total = ZarCents(100_000_000);
    let shares = total.split_equal(7).unwrap();

    // Sum of shares must equal exact total
    assert_eq!(sum_zarcents(&shares), total);

    // Each share should account for the remainder distribution:
    // 100_000_000 / 7 = 14_285_714 rem 2, so first 2 shares get +1 cent
    let expected_first = 14_285_715;
    let expected_rest = 14_285_714;
    for share in shares.iter().take(2) {
        assert_eq!(*share, ZarCents(expected_first));
    }
    for share in shares.iter().skip(2) {
        assert_eq!(*share, ZarCents(expected_rest));
    }

    // Split R 100 across 3 parties (penny-perfect split pattern)
    let shares3 = ZarCents(100).split_equal(3).unwrap();
    assert_eq!(sum_zarcents(&shares3), ZarCents(100));
    assert_eq!(shares3, vec![ZarCents(34), ZarCents(33), ZarCents(33)]);

    // Split negative amount across 4 parties
    let neg_total = ZarCents(-200);
    let neg_shares = neg_total.split_equal(4).unwrap();
    assert_eq!(sum_zarcents(&neg_shares), neg_total);

    // Edge: split of 0 across 5 parties
    let zero_shares = ZarCents::ZERO.split_equal(5).unwrap();
    assert_eq!(sum_zarcents(&zero_shares), ZarCents::ZERO);
}

/// AC5: Overflow / negative / invalid input fail-closed error handling.
#[test]
fn ac5_overflow_negative_invalid_input_fail_closed() {
    // --- Overflow: i64::MAX + 1 ---
    assert_eq!(
        ZarCents(i64::MAX).checked_add(ZarCents(1)),
        Err(MoneyError::Overflow)
    );

    // --- Overflow: i64::MIN - 1 ---
    assert_eq!(
        ZarCents(i64::MIN).checked_sub(ZarCents(1)),
        Err(MoneyError::Overflow)
    );

    // --- Overflow: negating i64::MIN ---
    assert_eq!(ZarCents(i64::MIN).checked_neg(), Err(MoneyError::Overflow));

    // --- Overflow: from_rands overflow ---
    assert_eq!(ZarCents::from_rands(i64::MAX), Err(MoneyError::Overflow));

    // --- Division by zero ---
    assert_eq!(
        ZarCents(100).checked_div_round_half_even(0),
        Err(MoneyError::DivisionByZero)
    );
    assert_eq!(
        div_round_half_even_i128(10, 0),
        Err(MoneyError::DivisionByZero)
    );

    // --- split_equal division by zero ---
    assert_eq!(
        ZarCents(100).split_equal(0),
        Err(MoneyError::DivisionByZero)
    );

    // --- Negative input to PAYE ---
    assert!(calculate_paye_2026_27(ZarCents(-1_000), 30, true).is_err());

    // --- Negative input to calculate_monthly_uif ---
    assert!(calculate_monthly_uif(ZarCents(-500)).is_err());

    // --- Negative input to calculate_monthly_sdl ---
    assert!(calculate_monthly_sdl(ZarCents(-1_000), true).is_err());

    // --- Negative VAT rate rejected ---
    assert!(add_vat(ZarCents(1_000), -100).is_err());
    assert!(split_vat_inclusive(ZarCents(1_000), -1).is_err());

    // --- Negative loan principal rejected ---
    let bad_loan = LoanSpec {
        principal: ZarCents(-1_000),
        annual_rate_bps: 1_175,
        term_months: 12,
        balloon: ZarCents::ZERO,
    };
    assert!(build_amortisation_schedule(bad_loan).is_err());

    // --- Negative term_months rejected ---
    let bad_term = LoanSpec {
        principal: ZarCents(1_000),
        annual_rate_bps: 0,
        term_months: 0,
        balloon: ZarCents::ZERO,
    };
    assert!(build_amortisation_schedule(bad_term).is_err());

    // --- Stokvel: empty members rejected ---
    assert!(generate_stokvel_schedule(&StokvelConfig {
        members: vec![],
        monthly_contribution: ZarCents(100),
        start_year: 2026,
        start_month: 1,
    })
    .is_err());

    // --- Stokvel: zero contribution rejected ---
    assert!(generate_stokvel_schedule(&StokvelConfig {
        members: vec!["Test".into()],
        monthly_contribution: ZarCents(0),
        start_year: 2026,
        start_month: 1,
    })
    .is_err());

    // --- Electricity: negative block rates rejected ---
    let bad_tariff = IbtTariff {
        block1_limit_kwh_tenths: 3_500,
        block2_limit_kwh_tenths: 6_000,
        block1_rate_cents_per_kwh: -1,
        block2_rate_cents_per_kwh: 285,
        block3_rate_cents_per_kwh: 345,
    };
    assert!(calculate_electricity_cost(0, 1_000, bad_tariff, true).is_err());

    // --- parse_zar invalid inputs ---
    assert!(ZarCents::parse_zar("").is_err());
    assert!(ZarCents::parse_zar("R ").is_err());
    assert!(ZarCents::parse_zar("abc").is_err());
    assert!(ZarCents::parse_zar("1.2.3").is_err());
}
