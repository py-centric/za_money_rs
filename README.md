# za_money_rs

Pure FOSS (`Apache-2.0 OR MIT`) polyglot South African and general financial math library.

All calculations use exact 64-bit integer minor units (`ZarCents(i64)`), `i128` / `BigInt` intermediates, and Banker's rounding (round half to even) with zero floating-point drift.

## Capabilities

- **Exact ZAR Arithmetic (`ZarCents`)**: Checked add/sub/mul/bps, Banker's rounding, penny-perfect equal splitting, ISO 4217 formatting (`R 12,345.67`), and parsing.
- **South African VAT (15%)**: Exact exclusive-to-inclusive and inclusive-to-exclusive split guaranteeing `excl + vat == incl`.
- **SARS 2026/27 Payroll (`PAYE`, `UIF`, `SDL`)**: Official 7-bracket individual income tax schedule, primary/secondary/tertiary rebates (age <65, 65-74, 75+), UIF 1% capped at R 17,712.00/mo (R 177.12/mo), and SDL 1% employer levy.
- **Vehicle & Home-Loan Amortisation**: Exact integer-cent monthly schedules with **Balloon Payment & Residual Stress-Testing** (`Prime +/- delta bps`).
- **South African Stokvel Engine**: Rotational payout schedule generation and contribution ledger reconciliation (arrears, credits, unknown member detection).
- **Eskom / Municipal Prepaid Electricity IBT**: 3-block Inclining Block Tariff calculator in pure integer kWh tenths (`10 = 1.0 kWh`) for both kWh-to-ZAR and ZAR-to-kWh prepaid dispensing.

## Workspace Layout

- `crates/za-money-core`: Pure Rust library (`#![forbid(unsafe_code)]`, zero `unwrap`/`expect` in non-test code).
- `crates/za-money-ffi`: C-ABI shared and static library (`cdylib` + `staticlib`) with `include/za_money.h`.
- `bindings/ts`: Pure `BigInt` TypeScript package (`bun test`).
- `bindings/python`: Python `ctypes` bindings loading `libza_money_ffi.so` (`uv run pytest`).
- `bindings/flutter`: Dart/Flutter package with `dart:ffi` + pure-Dart fallback (`dart test`).
- `bindings/kotlin`: Kotlin JVM JNA wrapper (`ZaMoney.kt`, `build.gradle.kts`).

## Quick Verification

```bash
# Rust core + FFI
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p za-money-ffi

# TypeScript (pure BigInt)
(cd bindings/ts && bun test)

# Python (ctypes -> libza_money_ffi.so)
(cd bindings/python && uv run pytest)

# Dart / Flutter (dart:ffi + pure-Dart fallback)
(cd bindings/flutter && dart pub get && dart test)
```

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
