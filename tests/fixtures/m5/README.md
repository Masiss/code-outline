# M5 representative qualification corpus

This directory freezes the real-world sample used by the M5 capability
qualification test (`tests/m5_qualification.rs`). The corpus is intentionally
bounded to files accepted by the documented JS/Python/Go subset grammars at
the M5 baseline; broader stdlib probes and their known gaps are recorded in the
M5 audit and report instead of being hidden by changing the acceptance rule.

## Frozen real-world files

| File | Origin | Upstream license |
| --- | --- | --- |
| `real_world/javascript/{clone,compare,normalize}.js` | `@bcoe/v8-coverage` `src/lib/` from the local workspace dependency tree | MIT / ISC (see `licenses/`) |
| `real_world/python/colorsys.py` | CPython 3.14 standard library | PSF (see `licenses/PYTHON-LICENSE.txt`) |
| `real_world/python/contextvars.py` | CPython 3.14 standard library | PSF |
| `real_world/python/__hello__.py` | CPython 3.14 standard library | PSF |
| `real_world/python/keyword.py` | CPython 3.14 standard library | PSF |
| `real_world/go/s390x.go` | Go 1.27 standard library `src/cmd/asm/internal/arch/s390x.go` | BSD-3-Clause (see `licenses/GO-LICENSE`) |

Every file in this frozen directory is required to parse `Complete` with zero
diagnostics, remain lossless and schema-valid, and project without loss under
both `FullSyntax` and `Outline` plans. Malformed and unsupported fixtures live
outside this directory and are asserted explicitly as recovery/known-gap cases.
