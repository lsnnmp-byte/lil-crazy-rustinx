# Scratch-Lite v3.0

A **very lightweight, bloat-free Scratch-like visual programming
environment** built with custom-styled tkinter (ttk themed, modern flat
look, rounded buttons). Stdlib only — zero external dependencies.

- **v3.0.0** — custom tkinter theme, modern flat UI, rounded GO/stop pills
- **~20 MB target** — single-file executable
- **Green flag** — click GO to run your block stack
- **Drag & snap** — drag blocks from the palette into the script area
- **Stage + sprite** — move/turn/say/glide a sprite on stage
- **Right-click** a block to delete it and its stack

## Run

```bash
python3 scratch_lite.py
```

## Build Windows .exe + setup installer (on Windows)

PyInstaller on Linux cannot create a Windows `.exe`. Build on Windows:

```bash
pip install pyinstaller
python build_exe.py            # dist/ScratchLite.exe  (one-file, ~15–25 MB)
```

Then build the installer with Inno Setup:

```bash
iscc setup.iss                 # installer/ScratchLite-Setup-3.0.exe
```

## Version note

The repo's highest existing git tag is `v1.4.0` — there is **no version 3.0**
tag in the repository. This release is `v3.0.0` (set in `scratch_lite.py` as
`APP_VERSION`). If you'd like, I can create a `v3.0.0` git tag for this
release.

## Files

- `scratch_lite.py` — the app (custom tkinter, stdlib only)
- `build_exe.py` — PyInstaller builder
- `setup.iss` — Inno Setup installer script (Windows)
- `README_SCRATCH_LITE.md` — this file
