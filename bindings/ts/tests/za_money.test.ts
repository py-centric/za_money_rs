import { describe, expect, test } from "bun:test";
import {
  addVat,
  buildAmortisationSchedule,
  calculateElectricityCost,
  calculatePaye2026_27,
  DEFAULT_IBT_TARIFF,
  formatZar,
  generateStokvelSchedule,
  mulBps,
  splitVatInclusive,
  stressTestLoan,
  verifyStokvelLedger,
} from "../src/index.ts";

describe("za-money-rs TypeScript BigInt bindings", () => {
  test("ZarCents formatting and Banker's rounding", () => {
    expect(formatZar(1_234_567n)).toBe("R 12,345.67");
    expect(formatZar(-1_234_567n)).toBe("-R 12,345.67");
    expect(mulBps(10_000n, 1_500n)).toBe(1_500n);
    expect(mulBps(1n, 5_000n)).toBe(0n);
    expect(mulBps(3n, 5_000n)).toBe(2n);
  });

  test("SA VAT 15% add and inclusive split", () => {
    const added = addVat(10_000n);
    expect(added.vatCents).toBe(1_500n);
    expect(added.inclCents).toBe(11_500n);

    const split = splitVatInclusive(11_500n);
    expect(split.exclCents).toBe(10_000n);
    expect(split.vatCents).toBe(1_500n);
  });

  test("SARS 2026/27 PAYE, UIF cap, and SDL", () => {
    const paye = calculatePaye2026_27(5_000_000n, 35, true);
    expect(paye.annualTaxBeforeRebates).toBe(15_286_700n);
    expect(paye.annualPaye).toBe(13_563_200n);
    expect(paye.monthlyPaye).toBe(1_130_267n);
    expect(paye.monthlyUifEmployee).toBe(17_712n);
    expect(paye.monthlySdlEmployer).toBe(50_000n);
  });

  test("Vehicle loan with balloon and Prime +/- delta stress test", () => {
    const spec = {
      principal: 40_000_000n,
      annualRateBps: 1_175n,
      termMonths: 72,
      balloon: 12_000_000n,
    };
    const sched = buildAmortisationSchedule(spec);
    expect(sched.rows.length).toBe(72);
    expect(sched.rows[sched.rows.length - 1].closingBalance).toBe(12_000_000n);
    expect(sched.totalRepayment).toBe(spec.principal + sched.totalInterest);

    const stress = stressTestLoan(spec, [-100n, 0n, 200n]);
    expect(stress[0].monthlyDeltaVsBase < 0n).toBe(true);
    expect(stress[1].monthlyDeltaVsBase).toBe(0n);
    expect(stress[2].monthlyDeltaVsBase > 0n).toBe(true);
  });

  test("Stokvel schedule and ledger audit", () => {
    const cfg = {
      members: ["Thabo", "Naledi", "Sipho"],
      monthlyContribution: 100_000n,
      startYear: 2026,
      startMonth: 11,
    };
    const slots = generateStokvelSchedule(cfg);
    expect(slots[0].payoutAmount).toBe(300_000n);
    expect(slots[2].year).toBe(2027);
    expect(slots[2].month).toBe(1);

    const audit = verifyStokvelLedger(cfg, 1, [
      { cycleIndex: 1, member: "Thabo", amount: 100_000n },
      { cycleIndex: 1, member: "Naledi", amount: 100_000n },
      { cycleIndex: 1, member: "Sipho", amount: 80_000n },
    ]);
    expect(audit.isBalanced).toBe(false);
    expect(audit.totalArrears).toBe(20_000n);
  });

  test("Prepaid electricity IBT Block 1/2/3", () => {
    const res = calculateElectricityCost(3_000n, 4_000n, DEFAULT_IBT_TARIFF, true);
    expect(res.block1KwhTenths).toBe(500n);
    expect(res.block2KwhTenths).toBe(2_500n);
    expect(res.block3KwhTenths).toBe(1_000n);
    expect(res.subtotalExcl).toBe(117_000n);
    expect(res.vatCents).toBe(17_550n);
    expect(res.totalIncl).toBe(134_550n);
  });
});
