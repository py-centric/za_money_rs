"""Pure FOSS Python ctypes bindings for `za_money_rs`."""

from .ffi import ZaMoneyError, ZaMoneyFFI

__all__ = ["ZaMoneyError", "ZaMoneyFFI"]
