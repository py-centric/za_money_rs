package za.money

import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Pointer
import com.sun.jna.ptr.LongByReference

/**
 * Low-level JNA mapping to the `za_money_ffi` C-ABI shared library.
 */
interface ZaMoneyNative : Library {
    fun za_money_string_free(ptr: Pointer?)
    fun za_money_mul_bps(cents: Long, bps: Long, outCents: LongByReference): Int
    fun za_money_format_zar(cents: Long): Pointer?
    fun za_money_parse_zar(input: String, outCents: LongByReference): Int
    fun za_money_vat_add_json(exclCents: Long, rateBps: Long): Pointer?
    fun za_money_vat_split_inclusive_json(inclCents: Long, rateBps: Long): Pointer?
    fun za_money_paye_2026_27_json(
        monthlyGrossCents: Long,
        age: Byte,
        employerSdlLiable: Boolean,
    ): Pointer?
    fun za_money_loan_schedule_json(
        principalCents: Long,
        annualRateBps: Long,
        termMonths: Int,
        balloonCents: Long,
    ): Pointer?
    fun za_money_loan_stress_test_json(requestJson: String): Pointer?
    fun za_money_stokvel_schedule_json(configJson: String): Pointer?
    fun za_money_stokvel_verify_ledger_json(requestJson: String): Pointer?
    fun za_money_electricity_cost_json(
        priorKwhTenths: Long,
        purchaseKwhTenths: Long,
        includeVat: Boolean,
    ): Pointer?
    fun za_money_electricity_units_json(
        priorKwhTenths: Long,
        spendInclCents: Long,
        includeVat: Boolean,
    ): Pointer?
}

/**
 * Idiomatic Kotlin wrapper around `libza_money_ffi` using JNA.
 *
 * All native heap-allocated strings are deterministically freed via `za_money_string_free`.
 */
class ZaMoney(
    libraryName: String = "za_money_ffi",
) {
    private val native: ZaMoneyNative = Native.load(libraryName, ZaMoneyNative::class.java)

    private fun takeString(ptr: Pointer?): String {
        requireNotNull(ptr) { "za_money_ffi returned a null pointer" }
        return try {
            ptr.getString(0, "UTF-8")
        } finally {
            native.za_money_string_free(ptr)
        }
    }

    fun mulBps(cents: Long, bps: Long): Long {
        val out = LongByReference()
        val rc = native.za_money_mul_bps(cents, bps, out)
        check(rc == 0) { "za_money_mul_bps failed with status code $rc" }
        return out.value
    }

    fun formatZar(cents: Long): String = takeString(native.za_money_format_zar(cents))

    fun parseZar(text: String): Long {
        val out = LongByReference()
        val rc = native.za_money_parse_zar(text, out)
        check(rc == 0) { "za_money_parse_zar failed with status code $rc" }
        return out.value
    }

    fun addVatJson(exclCents: Long, rateBps: Long = 1_500L): String =
        takeString(native.za_money_vat_add_json(exclCents, rateBps))

    fun splitVatInclusiveJson(inclCents: Long, rateBps: Long = 1_500L): String =
        takeString(native.za_money_vat_split_inclusive_json(inclCents, rateBps))

    fun calculatePaye2026_27Json(
        monthlyGrossCents: Long,
        age: Int,
        employerSdlLiable: Boolean = true,
    ): String {
        require(age in 0..255) { "age must be in 0..255" }
        return takeString(
            native.za_money_paye_2026_27_json(
                monthlyGrossCents,
                age.toByte(),
                employerSdlLiable,
            ),
        )
    }

    fun buildLoanScheduleJson(
        principalCents: Long,
        annualRateBps: Long,
        termMonths: Int,
        balloonCents: Long = 0L,
    ): String =
        takeString(
            native.za_money_loan_schedule_json(
                principalCents,
                annualRateBps,
                termMonths,
                balloonCents,
            ),
        )

    fun stressTestLoanJson(requestJson: String): String =
        takeString(native.za_money_loan_stress_test_json(requestJson))

    fun generateStokvelScheduleJson(configJson: String): String =
        takeString(native.za_money_stokvel_schedule_json(configJson))

    fun verifyStokvelLedgerJson(requestJson: String): String =
        takeString(native.za_money_stokvel_verify_ledger_json(requestJson))

    fun calculateElectricityCostJson(
        priorKwhTenths: Long,
        purchaseKwhTenths: Long,
        includeVat: Boolean = true,
    ): String =
        takeString(
            native.za_money_electricity_cost_json(
                priorKwhTenths,
                purchaseKwhTenths,
                includeVat,
            ),
        )

    fun calculatePrepaidUnitsJson(
        priorKwhTenths: Long,
        spendInclCents: Long,
        includeVat: Boolean = true,
    ): String =
        takeString(
            native.za_money_electricity_units_json(
                priorKwhTenths,
                spendInclCents,
                includeVat,
            ),
        )
}
