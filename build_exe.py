#!/usr/bin/env python3
"""
Build Scratch-Lite v3.0 into a single-file executable with PyInstaller.

Run on Windows to produce a real .exe:

    python build_exe.py   -> dist/ScratchLite.exe

On Linux this produces a Linux binary (PyInstaller cannot cross-compile a
Windows .exe from Linux without a Windows toolchain/wine). For a Windows .exe,
copy scratch_lite.py + build_exe.py to a Windows machine and run the same
command.
"""

import subprocess
import sys
import os

HERE = os.path.dirname(os.path.abspath(__file__))
ENTRY = os.path.join(HERE, "scratch_lite.py")


def main():
    try:
        import PyInstaller  # noqa: F401
    except ImportError:
        print("PyInstaller not installed. Install with:")
        print("    pip install pyinstaller")
        sys.exit(1)

    cmd = [
        "pyinstaller",
        "--onefile",
        "--windowed",
        "--name", "ScratchLite",
        "--distpath", os.path.join(HERE, "dist"),
        "--workpath", os.path.join(HERE, "build"),
        ENTRY,
    ]
    print("Running:", " ".join(cmd))
    subprocess.check_call(cmd)
    print("\nDone. Executable in:", os.path.join(HERE, "dist", "ScratchLite*"))


if __name__ == "__main__":
    main()
