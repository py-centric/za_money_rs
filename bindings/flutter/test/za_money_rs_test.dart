import 'package:test/test.dart';
import 'package:za_money_rs/za_money_rs.dart';

void _runSharedSuite(String label, ZaMoney zm) {
  group(label, () {
    test('ZarCents format and Banker rounding', () {
      expect(zm.formatZar(1234567), equals('R 12,345.67'));
      expect(zm.formatZar(-1234567), equals('-R 12,345.67'));
      expect(zm.mulBps(10000, 1500), equals(1500));
      expect(zm.mulBps(1, 5000), equals(0));
      expect(zm.mulBps(3, 5000), equals(2));
    });

    test('SA VAT 15% add and split', () {
      final added = zm.addVat(10000);
      expect(added['vat_cents'], equals(1500));
      expect(added['incl_cents'], equals(11500));

      final split = zm.splitVatInclusive(11500);
      expect(split['excl_cents'], equals(10000));
      expect(split['vat_cents'], equals(1500));
    });

    test('SARS 2026/27 PAYE, UIF cap, and SDL', () {
      final paye = zm.calculatePaye2026_27(5000000, 35, employerSdlLiable: true);
      expect(paye['annual_paye'], equals(13563200));
      expect(paye['monthly_paye'], equals(1130267));
      expect(paye['monthly_uif_employee'], equals(17712));
      expect(paye['monthly_sdl_employer'], equals(50000));
    });

    test('Vehicle loan with balloon lands exact', () {
      final sched = zm.buildLoanSchedule(40000000, 1175, 72, balloonCents: 12000000);
      final rows = sched['rows'] as List;
      expect(rows.length, equals(72));
      expect((rows.last as Map)['closing_balance'], equals(12000000));
      expect(sched['total_repayment'], equals(40000000 + (sched['total_interest'] as int)));
    });

    test('Prepaid electricity IBT Block 1/2/3', () {
      final elec = zm.calculateElectricityCost(3000, 4000, includeVat: true);
      expect(elec['subtotal_excl'], equals(117000));
      expect(elec['vat_cents'], equals(17550));
      expect(elec['total_incl'], equals(134550));
    });
  });
}

void main() {
  final nativeZm = ZaMoney();
  test('native dart:ffi library loads in workspace', () {
    expect(nativeZm.isUsingNativeFfi, isTrue);
  });
  _runSharedSuite('dart:ffi native mode', nativeZm);
  _runSharedSuite('pure-Dart fallback mode', ZaMoney(forcePureDart: true));
}
