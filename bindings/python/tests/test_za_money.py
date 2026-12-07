"""Pytest verification suite for `za_money_rs` Python ctypes bindings."""

from __future__ import annotations

import pytest

from za_money_rs import ZaMoneyError, ZaMoneyFFI


@pytest.fixture(scope="module")
def zm() -> ZaMoneyFFI:
    return ZaMoneyFFI()


def test_zar_scalar_format_parse_and_mul_bps(zm: ZaMoneyFFI) -> None:
    assert zm.format_zar(1_234_567) == "R 12,345.67"
    assert zm.format_zar(-1_234_567) == "-R 12,345.67"
    assert zm.parse_zar("R 12,345.67") == 1_234_567
    assert zm.mul_bps(10_000, 1_500) == 1_500
    assert zm.mul_bps(1, 5_000) == 0
    assert zm.mul_bps(3, 5_000) == 2


def test_vat_15_add_and_split(zm: ZaMoneyFFI) -> None:
    added = zm.add_vat(10_000)
    assert added["vat_cents"] == 1_500
    assert added["incl_cents"] == 11_500

    split = zm.split_vat_inclusive(11_500)
    assert split["excl_cents"] == 10_000
    assert split["vat_cents"] == 1_500


def test_paye_2026_27_uif_and_sdl(zm: ZaMoneyFFI) -> None:
    res = zm.calculate_paye_2026_27(5_000_000, 35, True)
    assert res["annual_paye"] == 13_563_200
    assert res["monthly_paye"] == 1_130_267
    assert res["monthly_uif_employee"] == 17_712
    assert res["monthly_sdl_employer"] == 50_000


def test_loan_balloon_and_stress_test(zm: ZaMoneyFFI) -> None:
    sched = zm.build_amortisation_schedule(40_000_000, 1_175, 72, 12_000_000)
    assert len(sched["rows"]) == 72
    assert sched["rows"][-1]["closing_balance"] == 12_000_000
    assert sched["total_repayment"] == 40_000_000 + sched["total_interest"]

    stress = zm.stress_test_loan(40_000_000, 1_175, 72, 12_000_000, [-100, 0, 200])
    assert stress[0]["monthly_delta_vs_base"] < 0
    assert stress[1]["monthly_delta_vs_base"] == 0
    assert stress[2]["monthly_delta_vs_base"] > 0


def test_stokvel_and_electricity_ibt(zm: ZaMoneyFFI) -> None:
    slots = zm.generate_stokvel_schedule(["Thabo", "Naledi", "Sipho"], 100_000, 2026, 11)
    assert len(slots) == 3
    assert slots[0]["payout_amount"] == 300_000
    assert (slots[2]["year"], slots[2]["month"]) == (2027, 1)

    audit = zm.verify_stokvel_ledger(
        {
            "members": ["Thabo", "Naledi"],
            "monthly_contribution": 50_000,
            "start_year": 2026,
            "start_month": 1,
        },
        1,
        [
            {"cycle_index": 1, "member": "Thabo", "amount": 50_000},
            {"cycle_index": 1, "member": "Naledi", "amount": 30_000},
        ],
    )
    assert audit["is_balanced"] is False
    assert audit["total_arrears"] == 20_000

    elec = zm.calculate_electricity_cost(3_000, 4_000, True)
    assert elec["subtotal_excl"] == 117_000
    assert elec["vat_cents"] == 17_550
    assert elec["total_incl"] == 134_550

    units = zm.calculate_prepaid_units(0, 50_000, True)
    assert units["total_kwh_tenths"] == 1_932


def test_error_propagation(zm: ZaMoneyFFI) -> None:
    with pytest.raises(ZaMoneyError):
        zm.add_vat(10_000, -50)
