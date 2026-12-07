package za.money

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ZaMoneyTest {
    @Test
    fun scalarAndJsonSmokeTest() {
        val zm = ZaMoney()
        assertEquals("R 12,345.67", zm.formatZar(1_234_567L))
        assertEquals(1_234_567L, zm.parseZar("R 12,345.67"))
        assertEquals(1_500L, zm.mulBps(10_000L, 1_500L))

        val vat = zm.splitVatInclusiveJson(11_500L)
        assertTrue(vat.contains("\"excl_cents\":10000"))
        assertTrue(vat.contains("\"vat_cents\":1500"))

        val paye = zm.calculatePaye2026_27Json(5_000_000L, 35, true)
        assertTrue(paye.contains("\"monthly_uif_employee\":17712"))
    }
}
