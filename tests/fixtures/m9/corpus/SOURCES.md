# M9 C/C++/Java corpus provenance

Frozen before final M9 qualification. Twelve real-world files per language were
copied from locally installed upstream examples/tests with their licenses
preserved under `LICENSES/`. Filenames were prefixed for deterministic ordering.

## C (12)

- `c/libjpeg-turbo-example.c` — `/usr/share/doc/libjpeg-turbo/example.c` (libjpeg-turbo license)
- `c/libshout-example.c` — `/usr/share/doc/libshout/example.c` (libshout COPYING)
- `c/libshout-nonblocking.c` — `/usr/share/doc/libshout/nonblocking.c` (libshout COPYING)
- `c/mpfr-*.c` (5 files) — `/usr/share/doc/mpfr/examples/{can_round,divworst,rndo-add,sample,version}.c` (MPFR LGPL)
- `c/xz-*.c` (4 files) — `/usr/share/doc/xz/examples/{01_compress_easy,02_decompress,03_compress_custom,11_file_info}.c` (XZ Utils license)

## C++ (12)

- `cpp/flutter-asan-suppressions.cc` — Flutter engine `src/build/sanitizers/asan_suppressions.cc` (BSD-3-Clause)
- `cpp/flutter-precompile.cc` — Flutter engine `src/build/precompile.cc` (BSD-3-Clause)
- `cpp/indent_cpp_*.cpp` (5 files) — nvim-treesitter `tests/indent/cpp/` (Apache-2.0)
- `cpp/libopenmpt-example-cxx.cpp` — Debian libopenmpt example (BSD-3-Clause)
- `cpp/openexr-main.cpp` — `/usr/share/doc/OpenEXR/examples/main.cpp` (BSD-3-Clause)
- `cpp/source-highlight-console-main.cpp` — Debian source-highlight example (GPL)
- `cpp/zimg-*.cpp` (2 files) — Debian zimg examples (zimg license)

## Java (12)

- All files from Flutter engine 3.41.9 Android embedding sources under
  `engine/src/flutter/shell/platform/android/io/flutter/` (BSD-3-Clause):
  `BuildConfig`, `Build`, `ContentSizingFlag`, `ExclusiveAppComponent`,
  `FlutterActivityLaunchConfigs`, `FlutterApplication`,
  `FlutterEngineConfigurator`, `FlutterEngineProvider`, `FlutterImageView`,
  `FlutterInjector`, `FlutterMeasureSpec`, `Log`.
