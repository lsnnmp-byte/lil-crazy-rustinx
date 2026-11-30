# Scratch-Lite v3.0

A **very lightweight, bloat-free Scratch-like visual programming
environment**.

- **Original tkinter GUI & core logic unchanged** — same blocks, same
  stage, same sprite, same green-flag run, same drag-and-snap.
- **Execution backend swapped to a Rust VM** (`scratch_rt/`) via ctypes
  — compiles blocks to bytecode and runs them in a tight Rust loop
  (lower RAM than the pure-Python interpreter). Falls back to the
  original Python interpreter if the Rust shared library is missing.
- Stdlib `tkinter` only — zero external dependencies.
- Target well under 20 MB.

## Run (Linux)

```bash
./scratch_lite
# or
python3 scratch_lite.py
```

Requires `tkinter` (present in most Python builds) and a display. The
Rust backend (`scratch_rt/target/release/libscratch_rt.so`) is optional;
if absent, the app runs the original interpreter.

## Build Rust backend

```bash
cd scratch_rt
cargo build --release          # -> target/release/libscratch_rt.so
```

## Windows

### Self-contained ScratchLite.exe (recommended)

Must be built **on Windows** (see `BUILD_WINDOWS.md`):

```powershell
pip install pyinstaller
python build_exe.py            # dist/ScratchLite.exe
```

### NSIS installer on Linux (installs .py, needs Python on target)

```bash
makensis setup.nsi             # scratch_lite_setup_3.0.exe
```

This installer drops `scratch_lite.py` + shortcuts (Start Menu +
Desktop). The target Windows PC still needs Python + tkinter.

## Files

- `scratch_lite` — Linux executable launcher
- `scratch_lite.py` — the app (original tkinter GUI, Rust VM backend)
- `scratch_lite.desktop` — Linux desktop entry
- `scratch_bridge.py` — (removed; ctypes bridge merged into scratch_lite.py)
- `scratch_rt/` — Rust bytecode compiler + VM (`Cargo.toml`, `src/lib.rs`)
- `build_exe.py` — PyInstaller builder (run on Windows)
- `setup.nsi` — NSIS installer script (Linux)
- `setup.iss` — Inno Setup installer script (Windows)
- `setup.bat` — Windows setup builder (self-copying, builds .exe + git tag)
- `BUILD_WINDOWS.md` — how to build the self-contained .exe on Windows
- `README_SCRATCH_LITE.md` — this file
