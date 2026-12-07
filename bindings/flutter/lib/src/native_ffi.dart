/// Native `dart:ffi` loader for `libza_money_ffi`.
library;

import 'dart:convert';
import 'dart:ffi' as ffi;
import 'dart:io';

import 'package:ffi/ffi.dart';

typedef _FreeNative = ffi.Void Function(ffi.Pointer<Utf8>);
typedef _FreeDart = void Function(ffi.Pointer<Utf8>);

typedef _MulBpsNative = ffi.Int32 Function(
  ffi.Int64,
  ffi.Int64,
  ffi.Pointer<ffi.Int64>,
);
typedef _MulBpsDart = int Function(int, int, ffi.Pointer<ffi.Int64>);

typedef _FormatZarNative = ffi.Pointer<Utf8> Function(ffi.Int64);
typedef _FormatZarDart = ffi.Pointer<Utf8> Function(int);

typedef _VatJsonNative = ffi.Pointer<Utf8> Function(ffi.Int64, ffi.Int64);
typedef _VatJsonDart = ffi.Pointer<Utf8> Function(int, int);

typedef _PayeJsonNative = ffi.Pointer<Utf8> Function(
  ffi.Int64,
  ffi.Uint8,
  ffi.Bool,
);
typedef _PayeJsonDart = ffi.Pointer<Utf8> Function(int, int, bool);

typedef _LoanJsonNative = ffi.Pointer<Utf8> Function(
  ffi.Int64,
  ffi.Int64,
  ffi.Uint32,
  ffi.Int64,
);
typedef _LoanJsonDart = ffi.Pointer<Utf8> Function(int, int, int, int);

typedef _ElecCostJsonNative = ffi.Pointer<Utf8> Function(
  ffi.Uint64,
  ffi.Uint64,
  ffi.Bool,
);
typedef _ElecCostJsonDart = ffi.Pointer<Utf8> Function(int, int, bool);

/// Native C-ABI bridge using `dart:ffi`.
class ZaMoneyNativeFfi {
  ZaMoneyNativeFfi._(this._lib)
      : _free = _lib.lookupFunction<_FreeNative, _FreeDart>('za_money_string_free'),
        _mulBps = _lib.lookupFunction<_MulBpsNative, _MulBpsDart>('za_money_mul_bps'),
        _formatZar = _lib.lookupFunction<_FormatZarNative, _FormatZarDart>('za_money_format_zar'),
        _vatAdd = _lib.lookupFunction<_VatJsonNative, _VatJsonDart>('za_money_vat_add_json'),
        _vatSplit = _lib.lookupFunction<_VatJsonNative, _VatJsonDart>('za_money_vat_split_inclusive_json'),
        _paye = _lib.lookupFunction<_PayeJsonNative, _PayeJsonDart>('za_money_paye_2026_27_json'),
        _loan = _lib.lookupFunction<_LoanJsonNative, _LoanJsonDart>('za_money_loan_schedule_json'),
        _elecCost = _lib.lookupFunction<_ElecCostJsonNative, _ElecCostJsonDart>('za_money_electricity_cost_json');

  final ffi.DynamicLibrary _lib;
  final _FreeDart _free;
  final _MulBpsDart _mulBps;
  final _FormatZarDart _formatZar;
  final _VatJsonDart _vatAdd;
  final _VatJsonDart _vatSplit;
  final _PayeJsonDart _paye;
  final _LoanJsonDart _loan;
  final _ElecCostJsonDart _elecCost;

  /// Attempts to load `libza_money_ffi` from an explicit path, `ZA_MONEY_FFI_LIB`,
  /// or ancestor `target/release` / `target/debug` directories. Returns `null` if unavailable.
  static ZaMoneyNativeFfi? tryOpen({String? libraryPath}) {
    final candidates = <String>[];
    if (libraryPath != null && libraryPath.isNotEmpty) {
      candidates.add(libraryPath);
    }
    final envPath = Platform.environment['ZA_MONEY_FFI_LIB'];
    if (envPath != null && envPath.isNotEmpty) {
      candidates.add(envPath);
    }

    final libName = Platform.isLinux
        ? 'libza_money_ffi.so'
        : Platform.isMacOS
            ? 'libza_money_ffi.dylib'
            : 'za_money_ffi.dll';

    var dir = Directory.current;
    for (var i = 0; i < 6; i++) {
      candidates.add('${dir.path}/target/release/$libName');
      candidates.add('${dir.path}/target/debug/$libName');
      final parent = dir.parent;
      if (parent.path == dir.path) break;
      dir = parent;
    }

    for (final path in candidates) {
      if (File(path).existsSync()) {
        try {
          return ZaMoneyNativeFfi._(ffi.DynamicLibrary.open(path));
        } catch (_) {
          // Try next candidate
        }
      }
    }
    return null;
  }

  String _takeString(ffi.Pointer<Utf8> ptr) {
    if (ptr == ffi.nullptr) {
      throw StateError('za_money_ffi returned null pointer');
    }
    try {
      return ptr.toDartString();
    } finally {
      _free(ptr);
    }
  }

  dynamic _takeJson(ffi.Pointer<Utf8> ptr) {
    final decoded = jsonDecode(_takeString(ptr)) as Map<String, dynamic>;
    if (decoded.containsKey('error')) {
      throw StateError(decoded['error'].toString());
    }
    return decoded['ok'];
  }

  int mulBps(int cents, int bps) {
    final out = calloc<ffi.Int64>();
    try {
      final rc = _mulBps(cents, bps, out);
      if (rc != 0) throw StateError('za_money_mul_bps failed with code $rc');
      return out.value;
    } finally {
      calloc.free(out);
    }
  }

  String formatZar(int cents) => _takeString(_formatZar(cents));

  Map<String, dynamic> addVat(int exclCents, {int rateBps = 1500}) =>
      Map<String, dynamic>.from(_takeJson(_vatAdd(exclCents, rateBps)) as Map);

  Map<String, dynamic> splitVatInclusive(int inclCents, {int rateBps = 1500}) =>
      Map<String, dynamic>.from(_takeJson(_vatSplit(inclCents, rateBps)) as Map);

  Map<String, dynamic> calculatePaye2026_27(
    int monthlyGrossCents,
    int age, {
    bool employerSdlLiable = true,
  }) =>
      Map<String, dynamic>.from(
        _takeJson(_paye(monthlyGrossCents, age, employerSdlLiable)) as Map,
      );

  Map<String, dynamic> buildLoanSchedule(
    int principalCents,
    int annualRateBps,
    int termMonths, {
    int balloonCents = 0,
  }) =>
      Map<String, dynamic>.from(
        _takeJson(_loan(principalCents, annualRateBps, termMonths, balloonCents)) as Map,
      );

  Map<String, dynamic> calculateElectricityCost(
    int priorKwhTenths,
    int purchaseKwhTenths, {
    bool includeVat = true,
  }) =>
      Map<String, dynamic>.from(
        _takeJson(_elecCost(priorKwhTenths, purchaseKwhTenths, includeVat)) as Map,
      );
}
