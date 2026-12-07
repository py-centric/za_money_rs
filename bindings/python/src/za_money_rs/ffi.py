"""Python ctypes bindings for the `za_money_ffi` C-ABI shared library."""

from __future__ import annotations

import ctypes
import json
import os
import sys
from pathlib import Path
from typing import Any


class ZaMoneyError(RuntimeError):
    """Raised when the underlying `za_money_ffi` library returns an error."""


def _default_lib_name() -> str:
    if sys.platform.startswith("linux"):
        return "libza_money_ffi.so"
    if sys.platform == "darwin":
        return "libza_money_ffi.dylib"
    return "za_money_ffi.dll"


def _locate_library() -> Path:
    env_path = os.environ.get("ZA_MONEY_FFI_LIB")
    if env_path:
        p = Path(env_path)
        if p.is_file():
            return p

    lib_name = _default_lib_name()
    here = Path(__file__).resolve()
    # Walk upwards to find target/release or target/debug
    for parent in here.parents:
        for profile in ("release", "debug"):
            candidate = parent / "target" / profile / lib_name
            if candidate.is_file():
                return candidate
    raise FileNotFoundError(
        f"Could not locate {lib_name}. Build with `cargo build --release -p za-money-ffi` "
        "or set ZA_MONEY_FFI_LIB."
    )


class ZaMoneyFFI:
    """Thin, memory-safe ctypes wrapper around `libza_money_ffi`."""

    def __init__(self, lib_path: str | Path | None = None) -> None:
        resolved = Path(lib_path) if lib_path is not None else _locate_library()
        self._lib = ctypes.CDLL(str(resolved))
        self._configure_signatures()

    def _configure_signatures(self) -> None:
        lib = self._lib
        lib.za_money_string_free.argtypes = [ctypes.c_void_p]
        lib.za_money_string_free.restype = None

        lib.za_money_mul_bps.argtypes = [
            ctypes.c_int64,
            ctypes.c_int64,
            ctypes.POINTER(ctypes.c_int64),
        ]
        lib.za_money_mul_bps.restype = ctypes.c_int32

        lib.za_money_format_zar.argtypes = [ctypes.c_int64]
        lib.za_money_format_zar.restype = ctypes.c_void_p

        lib.za_money_parse_zar.argtypes = [ctypes.c_char_p, ctypes.POINTER(ctypes.c_int64)]
        lib.za_money_parse_zar.restype = ctypes.c_int32

        lib.za_money_vat_add_json.argtypes = [ctypes.c_int64, ctypes.c_int64]
        lib.za_money_vat_add_json.restype = ctypes.c_void_p

        lib.za_money_vat_split_inclusive_json.argtypes = [ctypes.c_int64, ctypes.c_int64]
        lib.za_money_vat_split_inclusive_json.restype = ctypes.c_void_p

        lib.za_money_paye_2026_27_json.argtypes = [ctypes.c_int64, ctypes.c_uint8, ctypes.c_bool]
        lib.za_money_paye_2026_27_json.restype = ctypes.c_void_p

        lib.za_money_loan_schedule_json.argtypes = [
            ctypes.c_int64,
            ctypes.c_int64,
            ctypes.c_uint32,
            ctypes.c_int64,
        ]
        lib.za_money_loan_schedule_json.restype = ctypes.c_void_p

        lib.za_money_loan_stress_test_json.argtypes = [ctypes.c_char_p]
        lib.za_money_loan_stress_test_json.restype = ctypes.c_void_p

        lib.za_money_stokvel_schedule_json.argtypes = [ctypes.c_char_p]
        lib.za_money_stokvel_schedule_json.restype = ctypes.c_void_p

        lib.za_money_stokvel_verify_ledger_json.argtypes = [ctypes.c_char_p]
        lib.za_money_stokvel_verify_ledger_json.restype = ctypes.c_void_p

        lib.za_money_electricity_cost_json.argtypes = [
            ctypes.c_uint64,
            ctypes.c_uint64,
            ctypes.c_bool,
        ]
        lib.za_money_electricity_cost_json.restype = ctypes.c_void_p

        lib.za_money_electricity_units_json.argtypes = [
            ctypes.c_uint64,
            ctypes.c_int64,
            ctypes.c_bool,
        ]
        lib.za_money_electricity_units_json.restype = ctypes.c_void_p

    def _take_string(self, ptr: int) -> str:
        if not ptr:
            raise ZaMoneyError("FFI returned null string pointer")
        try:
            raw = ctypes.cast(ptr, ctypes.c_char_p).value
            if raw is None:
                raise ZaMoneyError("FFI returned empty C string")
            return raw.decode("utf-8")
        finally:
            self._lib.za_money_string_free(ptr)

    def _take_json(self, ptr: int) -> Any:
        payload = json.loads(self._take_string(ptr))
        if "error" in payload:
            raise ZaMoneyError(str(payload["error"]))
        return payload["ok"]

    def mul_bps(self, cents: int, bps: int) -> int:
        out = ctypes.c_int64(0)
        rc = self._lib.za_money_mul_bps(cents, bps, ctypes.byref(out))
        if rc != 0:
            raise ZaMoneyError(f"za_money_mul_bps failed with code {rc}")
        return int(out.value)

    def format_zar(self, cents: int) -> str:
        ptr = self._lib.za_money_format_zar(cents)
        return self._take_string(ptr)

    def parse_zar(self, text: str) -> int:
        out = ctypes.c_int64(0)
        rc = self._lib.za_money_parse_zar(text.encode("utf-8"), ctypes.byref(out))
        if rc != 0:
            raise ZaMoneyError(f"za_money_parse_zar failed with code {rc}")
        return int(out.value)

    def add_vat(self, excl_cents: int, rate_bps: int = 1_500) -> dict[str, Any]:
        return self._take_json(self._lib.za_money_vat_add_json(excl_cents, rate_bps))

    def split_vat_inclusive(self, incl_cents: int, rate_bps: int = 1_500) -> dict[str, Any]:
        return self._take_json(self._lib.za_money_vat_split_inclusive_json(incl_cents, rate_bps))

    def calculate_paye_2026_27(
        self, monthly_gross_cents: int, age: int, employer_sdl_liable: bool = True
    ) -> dict[str, Any]:
        return self._take_json(
            self._lib.za_money_paye_2026_27_json(monthly_gross_cents, age, employer_sdl_liable)
        )

    def build_amortisation_schedule(
        self,
        principal_cents: int,
        annual_rate_bps: int,
        term_months: int,
        balloon_cents: int = 0,
    ) -> dict[str, Any]:
        return self._take_json(
            self._lib.za_money_loan_schedule_json(
                principal_cents, annual_rate_bps, term_months, balloon_cents
            )
        )

    def stress_test_loan(
        self,
        principal_cents: int,
        annual_rate_bps: int,
        term_months: int,
        balloon_cents: int,
        deltas_bps: list[int],
    ) -> list[dict[str, Any]]:
        req = {
            "spec": {
                "principal": principal_cents,
                "annual_rate_bps": annual_rate_bps,
                "term_months": term_months,
                "balloon": balloon_cents,
            },
            "deltas_bps": deltas_bps,
        }
        return self._take_json(
            self._lib.za_money_loan_stress_test_json(json.dumps(req).encode("utf-8"))
        )

    def generate_stokvel_schedule(
        self,
        members: list[str],
        monthly_contribution: int,
        start_year: int,
        start_month: int,
    ) -> list[dict[str, Any]]:
        cfg = {
            "members": members,
            "monthly_contribution": monthly_contribution,
            "start_year": start_year,
            "start_month": start_month,
        }
        return self._take_json(
            self._lib.za_money_stokvel_schedule_json(json.dumps(cfg).encode("utf-8"))
        )

    def verify_stokvel_ledger(
        self,
        config: dict[str, Any],
        completed_cycles: int,
        entries: list[dict[str, Any]],
    ) -> dict[str, Any]:
        req = {
            "config": config,
            "completed_cycles": completed_cycles,
            "entries": entries,
        }
        return self._take_json(
            self._lib.za_money_stokvel_verify_ledger_json(json.dumps(req).encode("utf-8"))
        )

    def calculate_electricity_cost(
        self, prior_kwh_tenths: int, purchase_kwh_tenths: int, include_vat: bool = True
    ) -> dict[str, Any]:
        return self._take_json(
            self._lib.za_money_electricity_cost_json(
                prior_kwh_tenths, purchase_kwh_tenths, include_vat
            )
        )

    def calculate_prepaid_units(
        self, prior_kwh_tenths: int, spend_incl_cents: int, include_vat: bool = True
    ) -> dict[str, Any]:
        return self._take_json(
            self._lib.za_money_electricity_units_json(
                prior_kwh_tenths, spend_incl_cents, include_vat
            )
        )
