/**
 * Pure BigInt TypeScript implementation matching `za-money-core` exact integer-cent math.
 * Zero floating-point arithmetic, zero proprietary dependencies.
 */

export const BPS_SCALE = 10_000n;
export const SA_VAT_RATE_BPS = 1_500n;
export const MONTHLY_BPS_DENOM = 120_000n;

export const REBATE_PRIMARY_2026_27 = 1_723_500n;
export const REBATE_SECONDARY_2026_27 = 944_400n;
export const REBATE_TERTIARY_2026_27 = 314_500n;
export const UIF_MONTHLY_CEILING = 1_771_200n;
export const UIF_RATE_BPS = 100n;
export const SDL_RATE_BPS = 100n;

export interface VatBreakdown {
  exclCents: bigint;
  vatCents: bigint;
  inclCents: bigint;
  rateBps: bigint;
}

export interface PayeBreakdown {
  monthlyGross: bigint;
  annualTaxable: bigint;
  annualTaxBeforeRebates: bigint;
  annualRebates: bigint;
  annualPaye: bigint;
  monthlyPaye: bigint;
  monthlyUifEmployee: bigint;
  monthlyUifEmployer: bigint;
  monthlySdlEmployer: bigint;
  monthlyNetPay: bigint;
  marginalRateBps: bigint;
}

export interface LoanSpec {
  principal: bigint;
  annualRateBps: bigint;
  termMonths: number;
  balloon: bigint;
}

export interface AmortisationRow {
  month: number;
  openingBalance: bigint;
  interest: bigint;
  principalPaid: bigint;
  instalment: bigint;
  closingBalance: bigint;
}

export interface AmortisationSchedule {
  spec: LoanSpec;
  monthlyInstalment: bigint;
  finalInstalment: bigint;
  balloonDue: bigint;
  totalInterest: bigint;
  totalRepayment: bigint;
  rows: AmortisationRow[];
}

export interface LoanStressScenario {
  deltaBps: bigint;
  effectiveRateBps: bigint;
  monthlyInstalment: bigint;
  monthlyDeltaVsBase: bigint;
  totalInterest: bigint;
  totalRepayment: bigint;
  balloonDue: bigint;
}

export interface StokvelConfig {
  members: string[];
  monthlyContribution: bigint;
  startYear: number;
  startMonth: number;
}

export interface StokvelPayoutSlot {
  cycleIndex: number;
  year: number;
  month: number;
  recipient: string;
  payoutAmount: bigint;
}

export interface StokvelContribution {
  cycleIndex: number;
  member: string;
  amount: bigint;
}

export interface MemberLedgerStatus {
  member: string;
  expectedCents: bigint;
  actualCents: bigint;
  arrearsCents: bigint;
  creditCents: bigint;
}

export interface StokvelAuditReport {
  completedCycles: number;
  totalExpected: bigint;
  totalCollected: bigint;
  totalArrears: bigint;
  totalCredits: bigint;
  unknownMembers: string[];
  memberStatuses: MemberLedgerStatus[];
  isBalanced: boolean;
}

export interface IbtTariff {
  block1LimitKwhTenths: bigint;
  block2LimitKwhTenths: bigint;
  block1RateCentsPerKwh: bigint;
  block2RateCentsPerKwh: bigint;
  block3RateCentsPerKwh: bigint;
}

export const DEFAULT_IBT_TARIFF: IbtTariff = {
  block1LimitKwhTenths: 3_500n,
  block2LimitKwhTenths: 6_000n,
  block1RateCentsPerKwh: 225n,
  block2RateCentsPerKwh: 285n,
  block3RateCentsPerKwh: 345n,
};

export interface ElectricityBreakdown {
  block1KwhTenths: bigint;
  block2KwhTenths: bigint;
  block3KwhTenths: bigint;
  totalKwhTenths: bigint;
  block1CostExcl: bigint;
  block2CostExcl: bigint;
  block3CostExcl: bigint;
  subtotalExcl: bigint;
  vatCents: bigint;
  totalIncl: bigint;
}

/** Exact integer division with Banker's rounding (round half to even). */
export function divRoundHalfEven(numerator: bigint, denominator: bigint): bigint {
  if (denominator === 0n) {
    throw new RangeError("division by zero");
  }
  const num = denominator < 0n ? -numerator : numerator;
  const den = denominator < 0n ? -denominator : denominator;

  const q = num / den;
  const r = num % den;
  const absR = r < 0n ? -r : r;
  const twiceR = absR * 2n;

  if (twiceR > den) {
    return num >= 0n ? q + 1n : q - 1n;
  }
  if (twiceR === den) {
    if (q % 2n !== 0n) {
      return num >= 0n ? q + 1n : q - 1n;
    }
    return q;
  }
  return q;
}

export function mulBps(cents: bigint, bps: bigint): bigint {
  return divRoundHalfEven(cents * bps, BPS_SCALE);
}

export function formatZar(cents: bigint): string {
  const negative = cents < 0n;
  const abs = negative ? -cents : cents;
  const whole = abs / 100n;
  const frac = (abs % 100n).toString().padStart(2, "0");
  const wholeStr = whole.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return negative ? `-R ${wholeStr}.${frac}` : `R ${wholeStr}.${frac}`;
}

export function addVat(exclCents: bigint, rateBps: bigint = SA_VAT_RATE_BPS): VatBreakdown {
  if (rateBps < 0n) {
    throw new RangeError("VAT rate cannot be negative");
  }
  const vatCents = mulBps(exclCents, rateBps);
  return {
    exclCents,
    vatCents,
    inclCents: exclCents + vatCents,
    rateBps,
  };
}

export function splitVatInclusive(
  inclCents: bigint,
  rateBps: bigint = SA_VAT_RATE_BPS,
): VatBreakdown {
  if (rateBps < 0n) {
    throw new RangeError("VAT rate cannot be negative");
  }
  const exclCents = divRoundHalfEven(inclCents * BPS_SCALE, BPS_SCALE + rateBps);
  return {
    exclCents,
    vatCents: inclCents - exclCents,
    inclCents,
    rateBps,
  };
}

interface TaxBracket {
  lower: bigint;
  baseTax: bigint;
  rateBps: bigint;
}

const SARS_BRACKETS_2026_27: readonly TaxBracket[] = [
  { lower: 0n, baseTax: 0n, rateBps: 1_800n },
  { lower: 23_710_000n, baseTax: 4_267_800n, rateBps: 2_600n },
  { lower: 37_050_000n, baseTax: 7_736_200n, rateBps: 3_100n },
  { lower: 51_280_000n, baseTax: 12_147_500n, rateBps: 3_600n },
  { lower: 67_300_000n, baseTax: 17_914_700n, rateBps: 3_900n },
  { lower: 85_790_000n, baseTax: 25_125_800n, rateBps: 4_100n },
  { lower: 181_700_000n, baseTax: 64_448_900n, rateBps: 4_500n },
];

export function calculatePaye2026_27(
  monthlyGross: bigint,
  age: number,
  employerSdlLiable: boolean,
): PayeBreakdown {
  if (monthlyGross < 0n) {
    throw new RangeError("monthlyGross cannot be negative");
  }
  const annualTaxable = monthlyGross * 12n;
  let chosen = SARS_BRACKETS_2026_27[0];
  for (const b of SARS_BRACKETS_2026_27) {
    if (annualTaxable >= b.lower) {
      chosen = b;
    }
  }
  const excess = annualTaxable - chosen.lower;
  const marginalTax = divRoundHalfEven(excess * chosen.rateBps, BPS_SCALE);
  const annualTaxBeforeRebates = chosen.baseTax + marginalTax;

  let annualRebates = REBATE_PRIMARY_2026_27;
  if (age >= 65) annualRebates += REBATE_SECONDARY_2026_27;
  if (age >= 75) annualRebates += REBATE_TERTIARY_2026_27;

  const annualPaye = annualTaxBeforeRebates > annualRebates ? annualTaxBeforeRebates - annualRebates : 0n;
  const monthlyPaye = divRoundHalfEven(annualPaye, 12n);
  const uifBase = monthlyGross > UIF_MONTHLY_CEILING ? UIF_MONTHLY_CEILING : monthlyGross;
  const monthlyUif = mulBps(uifBase, UIF_RATE_BPS);
  const monthlySdl = employerSdlLiable ? mulBps(monthlyGross, SDL_RATE_BPS) : 0n;

  return {
    monthlyGross,
    annualTaxable,
    annualTaxBeforeRebates,
    annualRebates,
    annualPaye,
    monthlyPaye,
    monthlyUifEmployee: monthlyUif,
    monthlyUifEmployer: monthlyUif,
    monthlySdlEmployer: monthlySdl,
    monthlyNetPay: monthlyGross - monthlyPaye - monthlyUif,
    marginalRateBps: chosen.rateBps,
  };
}

function simulateEndingBalance(spec: LoanSpec, pmt: bigint): bigint {
  let balance = spec.principal;
  for (let m = 0; m < spec.termMonths; m++) {
    const interest = divRoundHalfEven(balance * spec.annualRateBps, MONTHLY_BPS_DENOM);
    balance = balance + interest - pmt;
  }
  return balance;
}

export function buildAmortisationSchedule(spec: LoanSpec): AmortisationSchedule {
  if (spec.principal <= 0n) throw new RangeError("principal must be positive");
  if (spec.termMonths <= 0) throw new RangeError("termMonths must be >= 1");
  if (spec.annualRateBps < 0n) throw new RangeError("annualRateBps cannot be negative");
  if (spec.balloon < 0n || spec.balloon >= spec.principal) {
    throw new RangeError("balloon must satisfy 0 <= balloon < principal");
  }

  let monthlyInstalment: bigint;
  if (spec.annualRateBps === 0n) {
    monthlyInstalment = divRoundHalfEven(spec.principal - spec.balloon, BigInt(spec.termMonths));
  } else {
    const firstInterest = divRoundHalfEven(spec.principal * spec.annualRateBps, MONTHLY_BPS_DENOM);
    let lo = firstInterest;
    let hi = spec.principal + firstInterest + 100n;
    while (lo < hi) {
      const mid = lo + (hi - lo) / 2n;
      if (simulateEndingBalance(spec, mid) <= spec.balloon) {
        hi = mid;
      } else {
        lo = mid + 1n;
      }
    }
    monthlyInstalment = lo;
  }

  const rows: AmortisationRow[] = [];
  let balance = spec.principal;
  let totalInterest = 0n;
  let totalInstalments = 0n;
  let finalInstalment = monthlyInstalment;

  for (let month = 1; month <= spec.termMonths; month++) {
    const openingBalance = balance;
    const interest = divRoundHalfEven(openingBalance * spec.annualRateBps, MONTHLY_BPS_DENOM);
    let instalment: bigint;
    let principalPaid: bigint;
    let closingBalance: bigint;

    if (month === spec.termMonths) {
      principalPaid = openingBalance - spec.balloon;
      instalment = principalPaid + interest;
      closingBalance = spec.balloon;
      finalInstalment = instalment;
    } else {
      principalPaid = monthlyInstalment - interest;
      instalment = monthlyInstalment;
      closingBalance = openingBalance - principalPaid;
    }

    totalInterest += interest;
    totalInstalments += instalment;
    balance = closingBalance;

    rows.push({
      month,
      openingBalance,
      interest,
      principalPaid,
      instalment,
      closingBalance,
    });
  }

  return {
    spec,
    monthlyInstalment,
    finalInstalment,
    balloonDue: spec.balloon,
    totalInterest,
    totalRepayment: totalInstalments + spec.balloon,
    rows,
  };
}

export function stressTestLoan(baseSpec: LoanSpec, deltasBps: bigint[]): LoanStressScenario[] {
  const base = buildAmortisationSchedule(baseSpec);
  return deltasBps.map((deltaBps) => {
    const effectiveRateBps = baseSpec.annualRateBps + deltaBps;
    if (effectiveRateBps < 0n) {
      throw new RangeError("effective rate cannot be negative");
    }
    const sched = buildAmortisationSchedule({ ...baseSpec, annualRateBps: effectiveRateBps });
    return {
      deltaBps,
      effectiveRateBps,
      monthlyInstalment: sched.monthlyInstalment,
      monthlyDeltaVsBase: sched.monthlyInstalment - base.monthlyInstalment,
      totalInterest: sched.totalInterest,
      totalRepayment: sched.totalRepayment,
      balloonDue: sched.balloonDue,
    };
  });
}

export function generateStokvelSchedule(config: StokvelConfig): StokvelPayoutSlot[] {
  if (config.members.length === 0) throw new RangeError("members cannot be empty");
  if (config.monthlyContribution <= 0n) throw new RangeError("monthlyContribution must be positive");
  if (config.startMonth < 1 || config.startMonth > 12) throw new RangeError("startMonth must be 1..12");

  const payoutAmount = config.monthlyContribution * BigInt(config.members.length);
  return config.members.map((recipient, idx) => {
    const totalMonths = config.startMonth - 1 + idx;
    const year = config.startYear + Math.floor(totalMonths / 12);
    const month = (totalMonths % 12) + 1;
    return {
      cycleIndex: idx + 1,
      year,
      month,
      recipient,
      payoutAmount,
    };
  });
}

export function verifyStokvelLedger(
  config: StokvelConfig,
  completedCycles: number,
  entries: StokvelContribution[],
): StokvelAuditReport {
  const expectedPerMember = config.monthlyContribution * BigInt(completedCycles);
  const totalExpected = expectedPerMember * BigInt(config.members.length);

  const totals = new Map<string, bigint>();
  for (const m of config.members) {
    totals.set(m, 0n);
  }
  const unknown = new Set<string>();
  for (const e of entries) {
    if (e.amount < 0n) throw new RangeError("contribution amount cannot be negative");
    if (totals.has(e.member)) {
      totals.set(e.member, (totals.get(e.member) ?? 0n) + e.amount);
    } else {
      unknown.add(e.member);
    }
  }

  let totalCollected = 0n;
  let totalArrears = 0n;
  let totalCredits = 0n;
  const memberStatuses: MemberLedgerStatus[] = [];

  for (const member of config.members) {
    const actual = totals.get(member) ?? 0n;
    totalCollected += actual;
    const arrears = actual < expectedPerMember ? expectedPerMember - actual : 0n;
    const credit = actual > expectedPerMember ? actual - expectedPerMember : 0n;
    totalArrears += arrears;
    totalCredits += credit;
    memberStatuses.push({
      member,
      expectedCents: expectedPerMember,
      actualCents: actual,
      arrearsCents: arrears,
      creditCents: credit,
    });
  }

  const unknownMembers = [...unknown].sort();
  return {
    completedCycles,
    totalExpected,
    totalCollected,
    totalArrears,
    totalCredits,
    unknownMembers,
    memberStatuses,
    isBalanced:
      unknownMembers.length === 0 &&
      totalArrears === 0n &&
      totalCredits === 0n &&
      totalCollected === totalExpected,
  };
}

function minBig(a: bigint, b: bigint): bigint {
  return a < b ? a : b;
}

export function calculateElectricityCost(
  priorKwhTenths: bigint,
  purchaseKwhTenths: bigint,
  tariff: IbtTariff = DEFAULT_IBT_TARIFF,
  includeVat: boolean = true,
): ElectricityBreakdown {
  let remaining = purchaseKwhTenths;
  let cursor = priorKwhTenths;

  const b1Cap = tariff.block1LimitKwhTenths > cursor ? tariff.block1LimitKwhTenths - cursor : 0n;
  const block1KwhTenths = minBig(remaining, b1Cap);
  remaining -= block1KwhTenths;
  cursor += block1KwhTenths;

  const b2Cap = tariff.block2LimitKwhTenths > cursor ? tariff.block2LimitKwhTenths - cursor : 0n;
  const block2KwhTenths = minBig(remaining, b2Cap);
  remaining -= block2KwhTenths;

  const block3KwhTenths = remaining;

  const block1CostExcl = divRoundHalfEven(block1KwhTenths * tariff.block1RateCentsPerKwh, 10n);
  const block2CostExcl = divRoundHalfEven(block2KwhTenths * tariff.block2RateCentsPerKwh, 10n);
  const block3CostExcl = divRoundHalfEven(block3KwhTenths * tariff.block3RateCentsPerKwh, 10n);
  const subtotalExcl = block1CostExcl + block2CostExcl + block3CostExcl;

  const vb = includeVat ? addVat(subtotalExcl, SA_VAT_RATE_BPS) : { vatCents: 0n, inclCents: subtotalExcl };

  return {
    block1KwhTenths,
    block2KwhTenths,
    block3KwhTenths,
    totalKwhTenths: purchaseKwhTenths,
    block1CostExcl,
    block2CostExcl,
    block3CostExcl,
    subtotalExcl,
    vatCents: vb.vatCents,
    totalIncl: vb.inclCents,
  };
}
