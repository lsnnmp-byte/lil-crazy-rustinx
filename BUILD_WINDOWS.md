# Building Scratch-Lite v3.0 on Windows

## One-command setup (recommended)

Copy these files to a Windows PC and run `setup.bat` as administrator:

```
setup.bat
setup.iss
scratch_lite.py
scratch_rt/
build_exe.py
```

`setup.bat` does everything automatically:
1. Copies source files from beside the bat
2. Downloads & installs **Git** (if missing)
3. Inits git repo + adds your remote
4. Downloads & installs **Python** (if missing)
5. Installs **PyInstaller**
6. **Builds `dist\ScratchLite.exe`** — self-contained, one-file, ~15–25 MB
7. Creates a **git release tag `v3.0.0`** and pushes it
8. Optionally builds **`installer\ScratchLite-Setup-3.0.exe`** via Inno Setup
   (Start Menu + Desktop shortcuts)

## What you get

| Output | Path | What it is |
|--------|------|-----------|
| App executable | `dist\ScratchLite.exe` | Self-contained Windows `.exe` — no Python needed on target |
| Setup installer | `installer\ScratchLite-Setup-3.0.exe` | Windows installer with shortcuts (if Inno Setup installed) |
| Git release tag | `v3.0.0` | Tagged release in the cloned repo |

## Manual steps (if you prefer)

```powershell
pip install pyinstaller
python build_exe.py            # dist/ScratchLite.exe
iscc setup.iss                 # installer/ScratchLite-Setup-3.0.exe
git tag v3.0.0 && git push origin v3.0.0
```

## Requirements on the Windows PC

- Internet access (to download Git + Python + PyInstaller)
- Administrator rights (for silent installs)
- Edit `REPO_URL` in `setup.bat` to point at your GitHub repo before running

## Notes

- The first run takes a few minutes (downloads Git + Python + PyInstaller).
- Subsequent runs are fast — everything is cached/installed already.
- If you already have Git and Python, setup.bat skips those steps.
- Push the tag only works if you have write access to the remote repo.
