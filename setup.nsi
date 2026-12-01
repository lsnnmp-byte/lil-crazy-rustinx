; Scratch-Lite v3.0 — NSIS installer script
; Built on Linux with makensis — no Wine needed.
; Build: makensis setup.nsi   ->  scratch_lite_setup_3.0.exe
;
; IMPORTANT: This installs the tkinter/Python app. The target Windows PC
; needs Python + tkinter (python.org installer) to run scratch_lite.py.
;
; To get a self-contained ScratchLite.exe (no Python needed on target),
; build on Windows: see BUILD_WINDOWS.md

!define APP_NAME "Scratch-Lite"
!define APP_VERSION "3.0.0"
!define APP_PUBLISHER "retro_os"

OutFile "scratch_lite_setup_3.0.exe"
InstallDir "$PROGRAMFILES64\${APP_NAME}"
RequestExecutionLevel admin
ShowInstDetails show
ShowUninstDetails show

Section "MainSection" SEC01
    SetOutPath "$INSTDIR"
    File "scratch_lite.py"
    File "build_exe.py"
    File "README_SCRATCH_LITE.md"
    SetOutPath "$INSTDIR\scratch_rt"
    File /r "scratch_rt\*"

    WriteRegStr HKLM "Software\${APP_NAME}" "" "$INSTDIR"
    WriteRegStr HKLM "Software\${APP_NAME}" "Version" "${APP_VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "DisplayName" "${APP_NAME} ${APP_VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "Publisher" "${APP_PUBLISHER}"

    CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\scratch_lite.py" "" "$INSTDIR" 0
    CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\scratch_lite.py" "" "$INSTDIR" 0

    ; Launch the app after install (requires Python on target PC)
    ExecShell "open" "$INSTDIR\scratch_lite.py"
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\scratch_lite.py"
    Delete "$INSTDIR\build_exe.py"
    Delete "$INSTDIR\README_SCRATCH_LITE.md"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR\scratch_rt"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$DESKTOP\${APP_NAME}.lnk"
    DeleteRegKey HKLM "Software\${APP_NAME}"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
SectionEnd
