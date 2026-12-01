@echo off
::==============================================================================
:: Scratch-Lite v3.0 — Windows Launcher
::==============================================================================
:: Runs scratch_lite.py directly.
:: Downloads Python if missing, then launches the app.
::
:: Just double-click setup.bat (run as administrator).
::==============================================================================

setlocal enabledelayedexpansion

::------------------------------------------------------------------------------
:: Configuration
::------------------------------------------------------------------------------
set "REPO_URL=https://github.com/lsnnmp-byte/scratch-lite.git"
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
:: Pause helper
::------------------------------------------------------------------------------
:pause_now
echo.
echo   --- PRESS ANY KEY TO CONTINUE ---
pause >nul
goto :eof

::------------------------------------------------------------------------------
:: Step 0: Copy source files
::------------------------------------------------------------------------------
echo [0/3] Copying source files...
if not exist "%WORK_DIR%" mkdir "%WORK_DIR%"

copy "%SCRIPT_DIR%scratch_lite.py" "%WORK_DIR%\" >nul 2>&1
copy "%SCRIPT_DIR%README_SCRATCH_LITE.md" "%WORK_DIR%\" >nul 2>&1

if not exist "%WORK_DIR%\scratch_lite.py" (
    echo ERROR: scratch_lite.py not found next to setup.bat.
    echo       Place setup.bat in the same folder as scratch_lite.py.
    echo.
    pause
    goto end
)
echo   OK: scratch_lite.py copied.
goto pause_now

::------------------------------------------------------------------------------
:: Step 1: Python
::------------------------------------------------------------------------------
:step1
echo [1/2] Checking for Python...
set "PYTHON_EXE=python"
where python >nul 2>&1
if errorlevel 1 (
    echo   Python not found. Downloading Python 3.11.9 (64-bit)...
    powershell -Command "Invoke-WebRequest -Uri '%PYTHON_URL%' -OutFile '%PYTHON_INSTALLER%'"
    if not exist "%PYTHON_INSTALLER%" (
        echo   ERROR: Failed to download Python installer.
        echo.
        pause
        goto end
    )
    echo   Installing Python (silent, all users)...
    "%PYTHON_INSTALLER%" /quiet InstallAllUsers=1 PrependPath=1 Include_test=0 Include_doc=0
    if errorlevel 1 (
        echo   ERROR: Python installation failed.
        echo.
        pause
        goto end
    )
    echo   Python installed.
)
python --version >nul 2>&1
if errorlevel 1 (
    echo   ERROR: Python not on PATH after install.
    echo   Please install Python manually from https://python.org
    echo.
    pause
    goto end
)
echo   OK: Python ready.
goto pause_now

::------------------------------------------------------------------------------
:: Step 2: Run the app
::------------------------------------------------------------------------------
:step2
echo [2/2] Launching Scratch-Lite...
cd /d "%WORK_DIR%"
echo   Running: python scratch_lite.py
echo.
python scratch_lite.py
set "APP_EXIT=%errorlevel%"
echo.
echo   Scratch-Lite exited with code: %APP_EXIT%

if "%APP_EXIT%"=="0" (
    echo   App closed normally.
) else (
    echo   ERROR: App exited with error.
    echo   Make sure tkinter is installed (usually included with Python).
    echo.
)

goto pause_now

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
echo ========================================================================
echo   SETUP FAILED.
echo ========================================================================
echo.
pause
