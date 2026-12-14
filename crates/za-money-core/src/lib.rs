#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! Pure FOSS South African and general financial math library (`za-money-core`).
//!
//! All monetary calculations use exact 64-bit integer minor units (`ZarCents(i64)`),
//! `i128` overflow-safe intermediates, and Banker's rounding (round half to even).

/// Eskom and municipal prepaid electricity Inclining Block Tariff (IBT) calculations.
pub mod electricity;
/// Error types returned by financial math operations.
pub mod error;
/// Vehicle and home-loan amortisation schedules with balloon payment and residual stress-testing.
pub mod loan;
/// SARS 2026/27 individual PAYE tax brackets, rebates, UIF, and SDL calculations.
pub mod paye;
/// South African Stokvel rotational payout schedules and contribution ledger auditing.
pub mod stokvel;
/// South African 15% VAT inclusive and exclusive calculations.
pub mod vat;
/// Exact 64-bit integer minor-unit ZAR arithmetic and ISO 4217 formatting.
pub mod zar;

pub use electricity::{
    calculate_electricity_cost, calculate_prepaid_units, ElectricityBreakdown, IbtTariff,
};
pub use error::MoneyError;
pub use loan::{
    build_amortisation_schedule, stress_test_loan, AmortisationRow, AmortisationSchedule, LoanSpec,
    LoanStressScenario,
};
pub use paye::{
    annual_rebates_2026_27, calculate_monthly_sdl, calculate_monthly_uif, calculate_paye_2026_27,
    PayeBreakdown, TaxBracket, REBATE_PRIMARY_2026_27, REBATE_SECONDARY_2026_27,
    REBATE_TERTIARY_2026_27, SARS_BRACKETS_2026_27, SDL_ANNUAL_PAYROLL_THRESHOLD, SDL_RATE_BPS,
    UIF_MONTHLY_CEILING, UIF_RATE_BPS,
};
pub use stokvel::{
    generate_stokvel_schedule, verify_stokvel_ledger, MemberLedgerStatus, StokvelAuditReport,
    StokvelConfig, StokvelContribution, StokvelPayoutSlot,
};
pub use vat::{
    add_vat, add_vat_15, split_vat_15_inclusive, split_vat_inclusive, VatBreakdown, SA_VAT_RATE_BPS,
};
pub use zar::{div_round_half_even_i128, ZarCents, BPS_SCALE};
