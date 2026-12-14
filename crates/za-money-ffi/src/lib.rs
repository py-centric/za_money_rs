//! C-ABI FFI surface for `za-money-core`.

use std::ffi::{c_char, CStr, CString};
use std::ptr;

use serde::{Deserialize, Serialize};
use za_money_core::{
    add_vat, build_amortisation_schedule, calculate_electricity_cost, calculate_paye_2026_27,
    calculate_prepaid_units, generate_stokvel_schedule, split_vat_inclusive, stress_test_loan,
    verify_stokvel_ledger, IbtTariff, LoanSpec, StokvelConfig, StokvelContribution, ZarCents,
};

/// Status code: operation succeeded.
pub const ZA_MONEY_OK: i32 = 0;
/// Status code: null pointer passed to FFI function.
pub const ZA_MONEY_ERR_NULL_PTR: i32 = 1;
/// Status code: invalid UTF-8 string passed to FFI function.
pub const ZA_MONEY_ERR_INVALID_UTF8: i32 = 2;
/// Status code: calculation or parse error.
pub const ZA_MONEY_ERR_CALC: i32 = 3;

#[derive(Serialize)]
struct OkEnvelope<T: Serialize> {
    ok: T,
}

#[derive(Serialize)]
struct ErrEnvelope {
    error: String,
}

#[derive(Deserialize)]
struct LoanStressRequest {
    spec: LoanSpec,
    deltas_bps: Vec<i64>,
}

#[derive(Deserialize)]
struct StokvelVerifyRequest {
    config: StokvelConfig,
    completed_cycles: usize,
    entries: Vec<StokvelContribution>,
}

fn into_c_string(s: String) -> *mut c_char {
    match CString::new(s) {
        Ok(cs) => cs.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

fn json_result<T: Serialize, E: std::fmt::Display>(res: Result<T, E>) -> *mut c_char {
    let serialized = match res {
        Ok(val) => serde_json::to_string(&OkEnvelope { ok: val }),
        Err(err) => serde_json::to_string(&ErrEnvelope {
            error: err.to_string(),
        }),
    };
    match serialized {
        Ok(s) => into_c_string(s),
        Err(err) => into_c_string(format!(r#"{{"error":"serialization failed: {err}"}}"#)),
    }
}

/// Helper to read a NUL-terminated C string safely.
///
/// # Safety
/// `ptr` must be either null or point to a valid NUL-terminated UTF-8 string.
unsafe fn read_c_str(ptr: *const c_char) -> Result<String, &'static str> {
    if ptr.is_null() {
        return Err("null pointer");
    }
    // SAFETY: Caller guarantees ptr is a valid NUL-terminated C string.
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str()
        .map(str::to_owned)
        .map_err(|_| "invalid UTF-8")
}

/// Frees a string allocated by any `za_money_*` FFI function.
///
/// # Safety
/// `ptr` must be null or a pointer previously returned by this library and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn za_money_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: ptr was produced by CString::into_raw in this library.
        drop(unsafe { CString::from_raw(ptr) });
    }
}

/// Exact Banker's-rounded basis-points multiplication: `cents * bps / 10_000`.
///
/// # Safety
/// `out_cents` must be a valid writable pointer to `i64`.
#[no_mangle]
pub unsafe extern "C" fn za_money_mul_bps(cents: i64, bps: i64, out_cents: *mut i64) -> i32 {
    if out_cents.is_null() {
        return ZA_MONEY_ERR_NULL_PTR;
    }
    match ZarCents(cents).checked_mul_bps(bps) {
        Ok(val) => {
            // SAFETY: out_cents is non-null and caller-provided writable memory.
            unsafe {
                *out_cents = val.cents();
            }
            ZA_MONEY_OK
        }
        Err(_) => ZA_MONEY_ERR_CALC,
    }
}

/// Formats integer cents as ISO 4217 ZAR display string (e.g. `R 12,345.67`).
#[no_mangle]
pub extern "C" fn za_money_format_zar(cents: i64) -> *mut c_char {
    into_c_string(ZarCents(cents).format_zar())
}

/// Parses a ZAR display string into integer cents.
///
/// # Safety
/// `input` must be a valid NUL-terminated UTF-8 string and `out_cents` a writable pointer.
#[no_mangle]
pub unsafe extern "C" fn za_money_parse_zar(input: *const c_char, out_cents: *mut i64) -> i32 {
    if input.is_null() || out_cents.is_null() {
        return ZA_MONEY_ERR_NULL_PTR;
    }
    let text = match unsafe { read_c_str(input) } {
        Ok(s) => s,
        Err(_) => return ZA_MONEY_ERR_INVALID_UTF8,
    };
    match ZarCents::parse_zar(&text) {
        Ok(val) => {
            // SAFETY: out_cents is non-null and caller-provided writable memory.
            unsafe {
                *out_cents = val.cents();
            }
            ZA_MONEY_OK
        }
        Err(_) => ZA_MONEY_ERR_CALC,
    }
}

/// Adds VAT at `rate_bps` basis points to `excl_cents` and returns a JSON envelope.
#[no_mangle]
pub extern "C" fn za_money_vat_add_json(excl_cents: i64, rate_bps: i64) -> *mut c_char {
    json_result(add_vat(ZarCents(excl_cents), rate_bps))
}

/// Splits `incl_cents` into exclusive + VAT at `rate_bps` basis points and returns a JSON envelope.
#[no_mangle]
pub extern "C" fn za_money_vat_split_inclusive_json(incl_cents: i64, rate_bps: i64) -> *mut c_char {
    json_result(split_vat_inclusive(ZarCents(incl_cents), rate_bps))
}

/// Calculates SARS 2026/27 individual PAYE, UIF, and SDL and returns a JSON envelope.
#[no_mangle]
pub extern "C" fn za_money_paye_2026_27_json(
    monthly_gross_cents: i64,
    age: u8,
    employer_sdl_liable: bool,
) -> *mut c_char {
    json_result(calculate_paye_2026_27(
        ZarCents(monthly_gross_cents),
        age,
        employer_sdl_liable,
    ))
}

/// Builds a vehicle or home-loan amortisation schedule with optional balloon and returns JSON.
#[no_mangle]
pub extern "C" fn za_money_loan_schedule_json(
    principal_cents: i64,
    annual_rate_bps: i64,
    term_months: u32,
    balloon_cents: i64,
) -> *mut c_char {
    let spec = LoanSpec {
        principal: ZarCents(principal_cents),
        annual_rate_bps,
        term_months,
        balloon: ZarCents(balloon_cents),
    };
    json_result(build_amortisation_schedule(spec))
}

/// Runs Prime +/- delta bps residual stress tests from a JSON request payload.
///
/// # Safety
/// `request_json` must be a valid NUL-terminated UTF-8 JSON string.
#[no_mangle]
pub unsafe extern "C" fn za_money_loan_stress_test_json(
    request_json: *const c_char,
) -> *mut c_char {
    let raw = match unsafe { read_c_str(request_json) } {
        Ok(s) => s,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    let req: LoanStressRequest = match serde_json::from_str(&raw) {
        Ok(r) => r,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    json_result(stress_test_loan(req.spec, &req.deltas_bps))
}

/// Generates a rotational Stokvel payout schedule from a JSON `StokvelConfig`.
///
/// # Safety
/// `config_json` must be a valid NUL-terminated UTF-8 JSON string.
#[no_mangle]
pub unsafe extern "C" fn za_money_stokvel_schedule_json(config_json: *const c_char) -> *mut c_char {
    let raw = match unsafe { read_c_str(config_json) } {
        Ok(s) => s,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    let cfg: StokvelConfig = match serde_json::from_str(&raw) {
        Ok(c) => c,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    json_result(generate_stokvel_schedule(&cfg))
}

/// Verifies a Stokvel contribution ledger from a JSON request payload.
///
/// # Safety
/// `request_json` must be a valid NUL-terminated UTF-8 JSON string.
#[no_mangle]
pub unsafe extern "C" fn za_money_stokvel_verify_ledger_json(
    request_json: *const c_char,
) -> *mut c_char {
    let raw = match unsafe { read_c_str(request_json) } {
        Ok(s) => s,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    let req: StokvelVerifyRequest = match serde_json::from_str(&raw) {
        Ok(r) => r,
        Err(e) => return json_result::<(), _>(Err(e)),
    };
    json_result(verify_stokvel_ledger(
        &req.config,
        req.completed_cycles,
        &req.entries,
    ))
}

/// Calculates Eskom / municipal prepaid electricity IBT cost from kWh tenths.
#[no_mangle]
pub extern "C" fn za_money_electricity_cost_json(
    prior_kwh_tenths: u64,
    purchase_kwh_tenths: u64,
    include_vat: bool,
) -> *mut c_char {
    json_result(calculate_electricity_cost(
        prior_kwh_tenths,
        purchase_kwh_tenths,
        IbtTariff::default(),
        include_vat,
    ))
}

/// Calculates Eskom / municipal prepaid electricity IBT units dispensed for a Rand spend.
#[no_mangle]
pub extern "C" fn za_money_electricity_units_json(
    prior_kwh_tenths: u64,
    spend_incl_cents: i64,
    include_vat: bool,
) -> *mut c_char {
    json_result(calculate_prepaid_units(
        prior_kwh_tenths,
        ZarCents(spend_incl_cents),
        IbtTariff::default(),
        include_vat,
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn ffi_scalar_and_json_roundtrip() {
        let mut out: i64 = 0;
        let rc = unsafe { za_money_mul_bps(10_000, 1_500, &mut out) };
        assert_eq!(rc, ZA_MONEY_OK);
        assert_eq!(out, 1_500);

        let formatted = za_money_format_zar(1_234_567);
        assert!(!formatted.is_null());
        let text = unsafe { CStr::from_ptr(formatted) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { za_money_string_free(formatted) };
        assert_eq!(text, "R 12,345.67");

        let vat_ptr = za_money_vat_split_inclusive_json(11_500, 1_500);
        let vat_json = unsafe { CStr::from_ptr(vat_ptr) }
            .to_str()
            .unwrap()
            .to_owned();
        unsafe { za_money_string_free(vat_ptr) };
        let parsed: serde_json::Value = serde_json::from_str(&vat_json).unwrap();
        assert_eq!(parsed["ok"]["excl_cents"], 10_000);
        assert_eq!(parsed["ok"]["vat_cents"], 1_500);
    }
}
