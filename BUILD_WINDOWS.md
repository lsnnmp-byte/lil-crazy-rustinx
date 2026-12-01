# Install & Run Scratch-Lite v3.0

## Install

```bash
# Nothing to install — tkinter is built into Python.
python3 scratch_lite.py
```

If tkinter is missing:

- **Ubuntu/Debian:** `sudo apt-get install python3-tk`
- **Windows:** Reinstall Python from python.org and check "tcl/tk and IDLE"
- **macOS:** Comes with Python from python.org

## Run

```bash
python3 scratch_lite.py
```

## Optional: Rust VM backend (faster)

```bash
cd scratch_rt
cargo build --release
```

Then `scratch_lite.py` will use the Rust VM automatically. Falls back to Python interpreter if not built.
