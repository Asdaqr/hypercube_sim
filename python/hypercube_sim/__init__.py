from . import native as _native
from .native import Simulator as Simulator
from .stats import run_with_stats as run_with_stats

__doc__ = _native.__doc__
__all__ = ["Simulator", "run_with_stats"]
