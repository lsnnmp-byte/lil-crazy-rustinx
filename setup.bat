@echo off
::==============================================================================
:: Scratch-Lite v3.0 — Simple Windows Launcher
::==============================================================================
:: Runs scratch_lite.py directly. No .exe build needed.
:: Downloads Python if missing, then launches the app.
::
:: Just double-click setup.bat (run as administrator).
::==============================================================================

setlocal enabledelayedexpansion

::------------------------------------------------------------------------------
:: Configuration — REPO URL (preset — change if you want a different repo)
::------------------------------------------------------------------------------
set "REPO_URL=https://github.com/lsnnmp-byte/scratch-lite.git"

::------------------------------------------------------------------------------
:: Derived paths (based on where setup.bat lives)
::------------------------------------------------------------------------------
set "SCRIPT_DIR=%~dp0"
set "WORK_DIR=%CD%\scratch-lite"
set "APP_NAME=ScratchLite"
set "PYTHON_URL=https://www.python.org/ftp/python/3.11.9/python-3.11.9-amd64.exe"
set "PYTHON_INSTALLER=%TEMP%\python-installer.exe"

::------------------------------------------------------------------------------
:: Header
::------------------------------------------------------------------------------
echo.
echo ========================================================================
echo   Scratch-Lite v3.0 — Windows Launcher
echo ========================================================================
echo.
echo   Script dir : %SCRIPT_DIR%
echo   App dir    : %WORK_DIR%
echo   Repo URL   : %REPO_URL%
echo.

::------------------------------------------------------------------------------
:: Step 0: Copy source files from bat location
::------------------------------------------------------------------------------
echo [0/3] Copying source files...
if not exist "%WORK_DIR%" mkdir "%WORK_DIR%"

copy "%SCRIPT_DIR%scratch_lite.py" "%WORK_DIR%\" >nul 2>&1
copy "%SCRIPT_DIR%README_SCRATCH_LITE.md" "%WORK_DIR%\" >nul 2>&1

if not exist "%WORK_DIR%\scratch_lite.py" (
    echo ERROR: scratch_lite.py not found next to setup.bat.
    echo       Place setup.bat in the same folder as scratch_lite.py, OR
    echo       copy scratch_lite.py to:
    echo         - %SCRIPT_DIR%
    echo         - %CD%
    goto end
)
echo Source files copied.

::------------------------------------------------------------------------------
:: Step 1: Python
::------------------------------------------------------------------------------
echo [1/2] Checking for Python...
set "PYTHON_EXE=python"
where python >nul 2>&1
if errorlevel 1 (
    echo Python not found. Downloading Python 3.11.9 (64-bit)...
    powershell -Command "Invoke-WebRequest -Uri '%PYTHON_URL%' -OutFile '%PYTHON_INSTALLER%'"
    if not exist "%PYTHON_INSTALLER%" (
        echo ERROR: Failed to download Python installer.
        goto end
    )
    echo Installing Python (silent, all users)...
    "%PYTHON_INSTALLER%" /quiet InstallAllUsers=1 PrependPath=1 Include_test=0 Include_doc=0
    if errorlevel 1 (
        echo ERROR: Python installation failed.
        goto end
    )
    echo Python installed. Restart your terminal if needed.
)
python --version >nul 2>&1
if errorlevel 1 (
    echo ERROR: Python not on PATH after install.
    goto end
)
echo Python ready.

::------------------------------------------------------------------------------
:: Step 2: Run the app
::------------------------------------------------------------------------------
echo [2/2] Launching Scratch-Lite...
cd /d "%WORK_DIR%"
python scratch_lite.py

if errorlevel 1 (
    echo.
    echo ERROR: Scratch-Lite exited with an error.
    echo       Make sure tkinter is installed (usually included with Python).
) else (
    echo.
    echo Scratch-Lite closed normally.
)

::------------------------------------------------------------------------------
:: Done
::------------------------------------------------------------------------------
:finish
echo.
echo ========================================================================
echo   All done.
echo ========================================================================
echo   App dir   : %WORK_DIR%
echo   Run again : python "%WORK_DIR%\scratch_lite.py"
echo ========================================================================
echo.
pause
goto :eof

:end
echo.
echo ERROR: Setup failed. See messages above.
echo.
pause
