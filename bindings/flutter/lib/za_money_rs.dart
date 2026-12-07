/// Pure FOSS Dart/Flutter bindings for `za_money_rs`.
///
/// Automatically uses native `dart:ffi` (`libza_money_ffi`) when available,
/// and seamlessly falls back to the exact integer-cent pure-Dart implementation.
library;

import 'src/native_ffi.dart';
import 'src/pure_dart.dart';

export 'src/native_ffi.dart' show ZaMoneyNativeFfi;
export 'src/pure_dart.dart';

/// Unified client supporting both native `dart:ffi` and pure-Dart fallback.
class ZaMoney {
  /// Creates a `ZaMoney` instance. If [forcePureDart] is false, attempts to load
  /// `libza_money_ffi` first and falls back to pure-Dart if unavailable.
  ZaMoney({String? libraryPath, bool forcePureDart = false})
      : _native = forcePureDart ? null : ZaMoneyNativeFfi.tryOpen(libraryPath: libraryPath);

  final ZaMoneyNativeFfi? _native;

  /// True when backed by the compiled Rust `libza_money_ffi` shared library.
  bool get isUsingNativeFfi => _native != null;

  int mulBps(int cents, int bps) =>
      _native != null ? _native.mulBps(cents, bps) : pureMulBps(cents, bps);

  String formatZar(int cents) =>
      _native != null ? _native.formatZar(cents) : pureFormatZar(cents);

  Map<String, dynamic> addVat(int exclCents, {int rateBps = saVatRateBps}) =>
      _native != null
          ? _native.addVat(exclCents, rateBps: rateBps)
          : pureAddVat(exclCents, rateBps: rateBps);

  Map<String, dynamic> splitVatInclusive(int inclCents, {int rateBps = saVatRateBps}) =>
      _native != null
          ? _native.splitVatInclusive(inclCents, rateBps: rateBps)
          : pureSplitVatInclusive(inclCents, rateBps: rateBps);

  Map<String, dynamic> calculatePaye2026_27(
    int monthlyGrossCents,
    int age, {
    bool employerSdlLiable = true,
  }) =>
      _native != null
          ? _native.calculatePaye2026_27(
              monthlyGrossCents,
              age,
              employerSdlLiable: employerSdlLiable,
            )
          : pureCalculatePaye2026_27(
              monthlyGrossCents,
              age,
              employerSdlLiable: employerSdlLiable,
            );

  Map<String, dynamic> buildLoanSchedule(
    int principalCents,
    int annualRateBps,
    int termMonths, {
    int balloonCents = 0,
  }) =>
      _native != null
          ? _native.buildLoanSchedule(
              principalCents,
              annualRateBps,
              termMonths,
              balloonCents: balloonCents,
            )
          : pureBuildLoanSchedule(
              principalCents,
              annualRateBps,
              termMonths,
              balloonCents: balloonCents,
            );

  Map<String, dynamic> calculateElectricityCost(
    int priorKwhTenths,
    int purchaseKwhTenths, {
    bool includeVat = true,
  }) =>
      _native != null
          ? _native.calculateElectricityCost(
              priorKwhTenths,
              purchaseKwhTenths,
              includeVat: includeVat,
            )
          : pureCalculateElectricityCost(
              priorKwhTenths,
              purchaseKwhTenths,
              includeVat: includeVat,
            );
}
