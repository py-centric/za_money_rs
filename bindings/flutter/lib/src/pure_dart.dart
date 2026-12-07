/// Pure-Dart exact integer-cent fallback matching `za-money-core`.
///
/// Uses `BigInt` intermediates to guarantee zero overflow and zero floating-point drift
/// across native 64-bit VM and Flutter Web targets.
library;

final BigInt _bpsScale = BigInt.from(10000);
final BigInt _monthlyBpsDenom = BigInt.from(120000);
const int saVatRateBps = 1500;

/// Exact integer division with Banker's rounding (round half to even).
int divRoundHalfEven(BigInt numerator, BigInt denominator) {
  if (denominator == BigInt.zero) {
    throw ArgumentError('division by zero');
  }
  final num = denominator.isNegative ? -numerator : numerator;
  final den = denominator.isNegative ? -denominator : denominator;

  final q = num ~/ den;
  final r = num.remainder(den);
  final absR = r.abs();
  final twiceR = absR * BigInt.two;

  BigInt rounded;
  if (twiceR > den) {
    rounded = num.isNegative ? q - BigInt.one : q + BigInt.one;
  } else if (twiceR == den) {
    if (q.remainder(BigInt.two) != BigInt.zero) {
      rounded = num.isNegative ? q - BigInt.one : q + BigInt.one;
    } else {
      rounded = q;
    }
  } else {
    rounded = q;
  }
  return rounded.toInt();
}

int pureMulBps(int cents, int bps) {
  return divRoundHalfEven(BigInt.from(cents) * BigInt.from(bps), _bpsScale);
}

String pureFormatZar(int cents) {
  final negative = cents < 0;
  final abs = cents.abs();
  final whole = abs ~/ 100;
  final frac = (abs % 100).toString().padLeft(2, '0');
  final wholeRaw = whole.toString();
  final buf = StringBuffer();
  for (var i = 0; i < wholeRaw.length; i++) {
    if (i > 0 && (wholeRaw.length - i) % 3 == 0) {
      buf.write(',');
    }
    buf.write(wholeRaw[i]);
  }
  return negative ? '-R $buf.$frac' : 'R $buf.$frac';
}

Map<String, int> pureAddVat(int exclCents, {int rateBps = saVatRateBps}) {
  if (rateBps < 0) throw ArgumentError('VAT rate cannot be negative');
  final vat = pureMulBps(exclCents, rateBps);
  return {
    'excl_cents': exclCents,
    'vat_cents': vat,
    'incl_cents': exclCents + vat,
    'rate_bps': rateBps,
  };
}

Map<String, int> pureSplitVatInclusive(int inclCents, {int rateBps = saVatRateBps}) {
  if (rateBps < 0) throw ArgumentError('VAT rate cannot be negative');
  final excl = divRoundHalfEven(
    BigInt.from(inclCents) * _bpsScale,
    _bpsScale + BigInt.from(rateBps),
  );
  return {
    'excl_cents': excl,
    'vat_cents': inclCents - excl,
    'incl_cents': inclCents,
    'rate_bps': rateBps,
  };
}

class _Bracket {
  const _Bracket(this.lower, this.baseTax, this.rateBps);
  final int lower;
  final int baseTax;
  final int rateBps;
}

const List<_Bracket> _sars202627 = [
  _Bracket(0, 0, 1800),
  _Bracket(23710000, 4267800, 2600),
  _Bracket(37050000, 7736200, 3100),
  _Bracket(51280000, 12147500, 3600),
  _Bracket(67300000, 17914700, 3900),
  _Bracket(85790000, 25125800, 4100),
  _Bracket(181700000, 64448900, 4500),
];

Map<String, int> pureCalculatePaye2026_27(
  int monthlyGrossCents,
  int age, {
  bool employerSdlLiable = true,
}) {
  if (monthlyGrossCents < 0) {
    throw ArgumentError('monthlyGrossCents cannot be negative');
  }
  final annualTaxable = monthlyGrossCents * 12;
  var chosen = _sars202627.first;
  for (final b in _sars202627) {
    if (annualTaxable >= b.lower) chosen = b;
  }
  final excess = annualTaxable - chosen.lower;
  final marginalTax = pureMulBps(excess, chosen.rateBps);
  final annualTaxBeforeRebates = chosen.baseTax + marginalTax;

  var rebates = 1723500;
  if (age >= 65) rebates += 944400;
  if (age >= 75) rebates += 314500;

  final annualPaye =
      annualTaxBeforeRebates > rebates ? annualTaxBeforeRebates - rebates : 0;
  final monthlyPaye = divRoundHalfEven(BigInt.from(annualPaye), BigInt.from(12));
  final uifBase = monthlyGrossCents > 1771200 ? 1771200 : monthlyGrossCents;
  final monthlyUif = pureMulBps(uifBase, 100);
  final monthlySdl = employerSdlLiable ? pureMulBps(monthlyGrossCents, 100) : 0;

  return {
    'monthly_gross': monthlyGrossCents,
    'annual_taxable': annualTaxable,
    'annual_tax_before_rebates': annualTaxBeforeRebates,
    'annual_rebates': rebates,
    'annual_paye': annualPaye,
    'monthly_paye': monthlyPaye,
    'monthly_uif_employee': monthlyUif,
    'monthly_uif_employer': monthlyUif,
    'monthly_sdl_employer': monthlySdl,
    'monthly_net_pay': monthlyGrossCents - monthlyPaye - monthlyUif,
    'marginal_rate_bps': chosen.rateBps,
  };
}

BigInt _simulateEndBalance(int principal, int rateBps, int termMonths, BigInt pmt) {
  var balance = BigInt.from(principal);
  final rate = BigInt.from(rateBps);
  for (var m = 0; m < termMonths; m++) {
    final interest = BigInt.from(divRoundHalfEven(balance * rate, _monthlyBpsDenom));
    balance = balance + interest - pmt;
  }
  return balance;
}

Map<String, dynamic> pureBuildLoanSchedule(
  int principalCents,
  int annualRateBps,
  int termMonths, {
  int balloonCents = 0,
}) {
  final balloonBig = BigInt.from(balloonCents);
  int monthlyInstalment;
  if (annualRateBps == 0) {
    monthlyInstalment = divRoundHalfEven(
      BigInt.from(principalCents - balloonCents),
      BigInt.from(termMonths),
    );
  } else {
    final firstInterest = BigInt.from(
      divRoundHalfEven(BigInt.from(principalCents) * BigInt.from(annualRateBps), _monthlyBpsDenom),
    );
    var lo = firstInterest;
    var hi = BigInt.from(principalCents) + firstInterest + BigInt.from(100);
    while (lo < hi) {
      final mid = lo + ((hi - lo) ~/ BigInt.two);
      if (_simulateEndBalance(principalCents, annualRateBps, termMonths, mid) <= balloonBig) {
        hi = mid;
      } else {
        lo = mid + BigInt.one;
      }
    }
    monthlyInstalment = lo.toInt();
  }

  var balance = principalCents;
  var totalInterest = 0;
  var totalInstalments = 0;
  var finalInstalment = monthlyInstalment;
  final rows = <Map<String, int>>[];

  for (var month = 1; month <= termMonths; month++) {
    final opening = balance;
    final interest = divRoundHalfEven(
      BigInt.from(opening) * BigInt.from(annualRateBps),
      _monthlyBpsDenom,
    );
    int instalment;
    int principalPaid;
    int closing;
    if (month == termMonths) {
      principalPaid = opening - balloonCents;
      instalment = principalPaid + interest;
      closing = balloonCents;
      finalInstalment = instalment;
    } else {
      principalPaid = monthlyInstalment - interest;
      instalment = monthlyInstalment;
      closing = opening - principalPaid;
    }
    totalInterest += interest;
    totalInstalments += instalment;
    balance = closing;
    rows.add({
      'month': month,
      'opening_balance': opening,
      'interest': interest,
      'principal_paid': principalPaid,
      'instalment': instalment,
      'closing_balance': closing,
    });
  }

  return {
    'monthly_instalment': monthlyInstalment,
    'final_instalment': finalInstalment,
    'balloon_due': balloonCents,
    'total_interest': totalInterest,
    'total_repayment': totalInstalments + balloonCents,
    'rows': rows,
  };
}

Map<String, int> pureCalculateElectricityCost(
  int priorKwhTenths,
  int purchaseKwhTenths, {
  bool includeVat = true,
}) {
  const b1Limit = 3500;
  const b2Limit = 6000;
  var remaining = purchaseKwhTenths;
  var cursor = priorKwhTenths;

  final b1Cap = b1Limit > cursor ? b1Limit - cursor : 0;
  final b1 = remaining < b1Cap ? remaining : b1Cap;
  remaining -= b1;
  cursor += b1;

  final b2Cap = b2Limit > cursor ? b2Limit - cursor : 0;
  final b2 = remaining < b2Cap ? remaining : b2Cap;
  remaining -= b2;

  final b3 = remaining;

  final c1 = divRoundHalfEven(BigInt.from(b1) * BigInt.from(225), BigInt.from(10));
  final c2 = divRoundHalfEven(BigInt.from(b2) * BigInt.from(285), BigInt.from(10));
  final c3 = divRoundHalfEven(BigInt.from(b3) * BigInt.from(345), BigInt.from(10));
  final subtotal = c1 + c2 + c3;
  final vat = includeVat ? pureMulBps(subtotal, saVatRateBps) : 0;

  return {
    'block1_kwh_tenths': b1,
    'block2_kwh_tenths': b2,
    'block3_kwh_tenths': b3,
    'total_kwh_tenths': purchaseKwhTenths,
    'subtotal_excl': subtotal,
    'vat_cents': vat,
    'total_incl': subtotal + vat,
  };
}
