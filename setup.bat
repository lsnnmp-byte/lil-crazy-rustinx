@echo off
::==============================================================================
:: Scratch-Lite v3.0 — Windows Launcher
::==============================================================================
:: Double-click setup.bat (run as administrator).
:: Downloads Python if needed, then runs scratch_lite.py.
::==============================================================================

setlocal enabledelayedexpansion

set "SCRIPT_DIR=%~dp0"
set "WORK_DIR=%CD%\scratch-lite"
set "PYTHON_URL=https://www.python.org/ftp/python/3.11.9/python-3.11.9-amd64.exe"
set "PYTHON_INSTALLER=%TEMP%\python-installer.exe"

echo.
echo ========================================================================
echo   Scratch-Lite v3.0 — Windows Launcher
echo ========================================================================
echo.

::------------------------------------------------------------------------------
:: Step 0: Copy files
::------------------------------------------------------------------------------
echo [0/3] Copying scratch_lite.py...
if not exist "%WORK_DIR%" mkdir "%WORK_DIR%"
copy "%SCRIPT_DIR%scratch_lite.py" "%WORK_DIR%\" >nul 2>&1

if not exist "%WORK_DIR%\scratch_lite.py" (
    echo ERROR: scratch_lite.py not found next to setup.bat
    echo       Make sure both files are in the same folder.
    echo.
    pause
    goto end
)
echo   Done.

::------------------------------------------------------------------------------
:: Step 1: Check if real Python works
::------------------------------------------------------------------------------
echo [1/2] Checking Python...
python --version >nul 2>&1
if errorlevel 1 (
    echo   Python command not found. Downloading Python 3.11.9...
) else (
    for /f "tokens=*" %%v in ('python --version 2^>^&1') do set "PYVER=%%v"
    echo   Found: %%v
    echo   Testing if Python actually works...
    python -c "import tkinter; print('tkinter OK')" >nul 2>&1
    if errorlevel 1 (
        echo   Python found but tkinter missing or broken.
        echo   Reinstalling Python...
    ) else (
        echo   Python + tkinter OK.
        goto step2
    )
)

echo   Downloading Python 3.11.9 (64-bit)...
powershell -Command "Invoke-WebRequest -Uri '%PYTHON_URL%' -OutFile '%PYTHON_INSTALLER%'"
if not exist "%PYTHON_INSTALLER%" (
    echo   ERROR: Download failed.
    echo.
    pause
    goto end
)
echo   Installing Python...
"%PYTHON_INSTALLER%" /quiet InstallAllUsers=1 PrependPath=1 Include_test=0 Include_doc=0
if errorlevel 1 (
    echo   ERROR: Install failed.
    echo.
    pause
    goto end
)
echo   Python installed.

::------------------------------------------------------------------------------
:: Step 2: Run
::------------------------------------------------------------------------------
:step2
echo [2/2] Launching Scratch-Lite...
cd /d "%WORK_DIR%"
python scratch_lite.py

echo.
echo   App closed.
echo.
pause
goto :eof

:end
echo.
echo   Setup failed.
echo.
pause
