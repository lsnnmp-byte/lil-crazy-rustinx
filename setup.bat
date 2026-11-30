@echo off
::==============================================================================
:: Scratch-Lite v3.0 — Complete Windows Setup Builder (self-copying)
::==============================================================================
:: Runs on WINDOWS. Copies its own files, downloads Git + Python, builds the
:: .exe, creates a git repo + release tag, and optionally a setup installer.
::
:: Just double-click setup.bat (run as administrator). Edit REPO_URL below.
::==============================================================================

setlocal enabledelayedexpansion

::------------------------------------------------------------------------------
:: Configuration — EDIT THIS
::------------------------------------------------------------------------------
set "REPO_URL=https://github.com/your-username/scratch-lite.git"

::------------------------------------------------------------------------------
:: Derived paths (based on where setup.bat lives)
::------------------------------------------------------------------------------
set "SCRIPT_DIR=%~dp0"
set "WORK_DIR=%CD%\scratch-lite-build"
set "REPO_DIR=%WORK_DIR%\repo"
set "PYTHON_URL=https://www.python.org/ftp/python/3.11.9/python-3.11.9-amd64.exe"
set "GIT_URL=https://github.com/git-for-windows/git/releases/download/v2.47.1/Git-2.47.1-64-bit.exe"
set "PYTHON_INSTALLER=%TEMP%\python-installer.exe"
set "GIT_INSTALLER=%TEMP%\git-installer.exe"
set "APP_NAME=ScratchLite"

::------------------------------------------------------------------------------
:: Header
::------------------------------------------------------------------------------
echo.
echo ========================================================================
echo   Scratch-Lite v3.0 — Complete Windows Setup Builder
echo ========================================================================
echo.
echo   Script dir : %SCRIPT_DIR%
echo   Build dir  : %WORK_DIR%
echo.

::------------------------------------------------------------------------------
:: Step 0: Copy source files (search for scratch_lite.py)
::------------------------------------------------------------------------------
echo [0/7] Looking for scratch_lite.py...

set "SRC_DIR="

:: Check in order: script dir, current dir, Downloads, Desktop
for %%d in ("%SCRIPT_DIR%" "%CD%" "%USERPROFILE%\Downloads\" "%USERPROFILE%\Desktop\") do (
    if exist "%%d\scratch_lite.py" (
        set "SRC_DIR=%%~fd"
        goto found_source
    )
)

:found_source
if not defined SRC_DIR (
    echo ERROR: scratch_lite.py not found anywhere.
    echo       Place setup.bat in the same folder as scratch_lite.py, OR
    echo       copy scratch_lite.py to one of:
    echo         - %SCRIPT_DIR%
    echo         - %CD%
    echo         - %USERPROFILE%\Downloads\
    echo         - %USERPROFILE%\Desktop\
    goto end
)

echo   Found scratch_lite.py in: %SRC_DIR%

if not exist "%WORK_DIR%" mkdir "%WORK_DIR%"
if exist "%REPO_DIR%" rmdir /s /q "%REPO_DIR%"
mkdir "%REPO_DIR%"

copy "%SRC_DIR%\scratch_lite.py" "%REPO_DIR%\" >nul 2>&1
copy "%SRC_DIR%\build_exe.py" "%REPO_DIR%\" >nul 2>&1
copy "%SRC_DIR%\setup.iss" "%REPO_DIR%\" >nul 2>&1
xcopy "%SRC_DIR%\scratch_rt" "%REPO_DIR%\scratch_rt" /E /I /Q >nul 2>&1

if not exist "%REPO_DIR%\scratch_lite.py" (
    echo ERROR: scratch_lite.py not found next to setup.bat.
    echo       Make sure setup.bat is in the same folder as scratch_lite.py
    goto end
)
echo Source files copied.

::------------------------------------------------------------------------------
:: Step 1: Git
::------------------------------------------------------------------------------
echo [1/7] Checking for Git...
where git >nul 2>&1
if errorlevel 1 (
    echo Git not found. Downloading Git for Windows...
    powershell -Command "Invoke-WebRequest -Uri '%GIT_URL%' -OutFile '%GIT_INSTALLER%'"
    if not exist "%GIT_INSTALLER%" (
        echo ERROR: Failed to download Git installer.
        goto end
    )
    echo Installing Git (silent)...
    "%GIT_INSTALLER%" /VERYSILENT /NORESTART /NOCANCEL /SP- /COMPONENTS="icons,ext\reg,ext\reg\shellhere,assoc,assoc_sh"
    if errorlevel 1 (
        echo ERROR: Git installation failed.
        goto end
    )
    echo Git installed.
) else (
    echo Git already installed.
)

::------------------------------------------------------------------------------
:: Step 2: Init git repo + add remote
::------------------------------------------------------------------------------
echo [2/7] Initializing git repo...
cd /d "%REPO_DIR%"
if not exist ".git" (
    git init
    if errorlevel 1 (
        echo ERROR: git init failed.
        goto end
    )
)
git remote add origin "%REPO_URL%" >nul 2>&1
git fetch origin >nul 2>&1
if errorlevel 1 (
    echo NOTE: Could not fetch from remote (may not exist yet or no access).
) else (
    echo Connected to remote: %REPO_URL%
)

::------------------------------------------------------------------------------
:: Step 3: Python
::------------------------------------------------------------------------------
echo [3/7] Checking for Python...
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

::------------------------------------------------------------------------------
:: Step 4: PyInstaller
::------------------------------------------------------------------------------
echo [4/7] Installing PyInstaller...
python -m pip install --upgrade pip >nul 2>&1
python -m pip install pyinstaller >nul 2>&1
if errorlevel 1 (
    echo ERROR: Failed to install PyInstaller.
    goto end
)
echo PyInstaller installed.

::------------------------------------------------------------------------------
:: Step 5: Build .exe
::------------------------------------------------------------------------------
echo [5/7] Building ScratchLite.exe (one-file, windowed)...
python -m PyInstaller ^
    --onefile ^
    --windowed ^
    --name "%APP_NAME%" ^
    --distpath "%REPO_DIR%\dist" ^
    --workpath "%REPO_DIR%\build" ^
    "%REPO_DIR%\scratch_lite.py"
if errorlevel 1 (
    echo ERROR: PyInstaller build failed.
    goto end
)
if not exist "%REPO_DIR%\dist\%APP_NAME%.exe" (
    echo ERROR: Expected .exe not found.
    goto end
)
echo Build complete: %REPO_DIR%\dist\%APP_NAME%.exe

::------------------------------------------------------------------------------
:: Step 6: Git commit + release tag
::------------------------------------------------------------------------------
echo [6/7] Creating git release...
git config user.email "build@scratch-lite.local" >nul 2>&1
git config user.name "Scratch-Lite Builder" >nul 2>&1
git add -A
git commit -m "Build ScratchLite v3.0.0" >nul 2>&1
git tag v3.0.0 >nul 2>&1
if errorlevel 1 (
    echo NOTE: Tag v3.0.0 may already exist locally.
)
git push origin v3.0.0 >nul 2>&1
if errorlevel 1 (
    echo WARNING: Could not push tag (no remote access or no credentials).
    echo Local tag v3.0.0 is ready — push manually when you can.
) else (
    echo Release tag v3.0.0 created and pushed.
)

::------------------------------------------------------------------------------
:: Step 7: Optional Inno Setup installer
::------------------------------------------------------------------------------
echo [7/7] Checking for Inno Setup (iscc)...
where iscc >nul 2>&1
if errorlevel 1 (
    echo Inno Setup not found. Skipping setup installer.
    echo Install Inno Setup, then run: iscc setup.iss
) else (
    echo Building setup installer...
    iscc "%REPO_DIR%\setup.iss"
    if errorlevel 1 (
        echo WARNING: Inno Setup compilation failed.
    )
)

::------------------------------------------------------------------------------
:: Done
::------------------------------------------------------------------------------
:finish
echo.
echo ========================================================================
echo   All done.
echo ========================================================================
echo   Repo         : %REPO_DIR%
echo   App .exe     : %REPO_DIR%\dist\%APP_NAME%.exe
if exist "%REPO_DIR%\installer\%APP_NAME%-Setup-3.0.exe" (
    echo   Setup .exe : %REPO_DIR%\installer\%APP_NAME%-Setup-3.0.exe
)
echo   Git tag     : v3.0.0
echo.
echo   The .exe runs without Python installed.
echo   Run setup.bat again to rebuild.
echo ========================================================================
echo.
pause
goto :eof

:end
echo.
echo ERROR: Setup failed. See messages above.
echo.
pause
