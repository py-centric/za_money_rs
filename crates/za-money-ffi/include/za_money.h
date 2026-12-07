#ifndef ZA_MONEY_H
#define ZA_MONEY_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Status codes returned by scalar C-ABI functions. */
#define ZA_MONEY_OK 0
#define ZA_MONEY_ERR_NULL_PTR 1
#define ZA_MONEY_ERR_INVALID_UTF8 2
#define ZA_MONEY_ERR_CALC 3

/* Frees any heap-allocated UTF-8 string returned by za_money_* functions. */
void za_money_string_free(char *ptr);

/* Exact Banker's-rounded basis-points multiplication: cents * bps / 10000. */
int32_t za_money_mul_bps(int64_t cents, int64_t bps, int64_t *out_cents);

/* Formats integer cents as ISO 4217 ZAR display string (e.g. "R 12,345.67"). */
char *za_money_format_zar(int64_t cents);

/* Parses a ZAR display string into integer cents. */
int32_t za_money_parse_zar(const char *input, int64_t *out_cents);

/* JSON FFI endpoints: return {"ok": ...} or {"error": "..."}. Free with za_money_string_free. */
char *za_money_vat_add_json(int64_t excl_cents, int64_t rate_bps);
char *za_money_vat_split_inclusive_json(int64_t incl_cents, int64_t rate_bps);
char *za_money_paye_2026_27_json(int64_t monthly_gross_cents, uint8_t age, bool employer_sdl_liable);
char *za_money_loan_schedule_json(
    int64_t principal_cents,
    int64_t annual_rate_bps,
    uint32_t term_months,
    int64_t balloon_cents
);
char *za_money_loan_stress_test_json(const char *request_json);
char *za_money_stokvel_schedule_json(const char *config_json);
char *za_money_stokvel_verify_ledger_json(const char *request_json);
char *za_money_electricity_cost_json(
    uint64_t prior_kwh_tenths,
    uint64_t purchase_kwh_tenths,
    bool include_vat
);
char *za_money_electricity_units_json(
    uint64_t prior_kwh_tenths,
    int64_t spend_incl_cents,
    bool include_vat
);

#ifdef __cplusplus
}
#endif

#endif /* ZA_MONEY_H */
