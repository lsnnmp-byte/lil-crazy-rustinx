# Scratch-Lite v3.0

A **very lightweight, bloat-free Scratch-like visual programming
environment**.

## Install

```bash
# Nothing to install — tkinter is built into Python.
# Just run the file:
python3 scratch_lite.py
```

That's it. No `pip install` needed — `tkinter` comes with Python.

## Run

```bash
python3 scratch_lite.py
```

## Features

- **Drag blocks** from the palette into the script area
- **Snap them together** (they click into place)
- **Click the green "GO" flag** to run your program
- **Click the red stop button** to halt
- **Right-click** a block to delete it
- **Rust VM backend** (optional): compiles blocks to bytecode for speed
  - Build: `cd scratch_rt && cargo build --release`
  - Falls back to Python interpreter if not available

## Blocks

Events: when green flag clicked
Motion: move, turn, go to, glide
Looks: say, think, change size, clear effects
Control: wait, repeat, forever, stop all
Operators / Sensing: stub blocks

## Files

- `scratch_lite.py` — the app (single file, stdlib tkinter only)
- `scratch_rt/` — optional Rust bytecode VM backend
