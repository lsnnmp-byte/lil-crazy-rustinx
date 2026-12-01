; Scratch-Lite v3.0 — NSIS installer script
; Build on Windows: makensis setup.nsi   ->  scratch_lite_setup_3.0.exe
;
; This installs the SELF-CONTAINED ScratchLite.exe (built by setup.bat).
; No Python needed on the target PC.
;
; Build order on Windows:
;   1. setup.bat   -> builds dist\ScratchLite.exe
;   2. iscc setup.iss  OR  makensis setup.nsi   -> creates setup installer

!define APP_NAME "Scratch-Lite"
!define APP_VERSION "3.0.0"
!define APP_PUBLISHER "retro_os"
!define APP_EXE "ScratchLite.exe"

OutFile "scratch_lite_setup_3.0.exe"
InstallDir "$PROGRAMFILES64\${APP_NAME}"
RequestExecutionLevel admin
ShowInstDetails show
ShowUninstDetails show

Section "MainSection" SEC01
    SetOutPath "$INSTDIR"
    File "dist\${APP_EXE}"
    File "README_SCRATCH_LITE.md"

    WriteRegStr HKLM "Software\${APP_NAME}" "" "$INSTDIR"
    WriteRegStr HKLM "Software\${APP_NAME}" "Version" "${APP_VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "DisplayName" "${APP_NAME} ${APP_VERSION}"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}" "Publisher" "${APP_PUBLISHER}"

    CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR" 0
    CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR" 0

    ; Launch the self-contained app after install (no Python needed)
    ExecShell "open" "$INSTDIR\${APP_EXE}"
SectionEnd

Section "Uninstall"
    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\Uninstall.exe"
    Delete "$INSTDIR\README_SCRATCH_LITE.md"
    RMDir "$INSTDIR"
    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$DESKTOP\${APP_NAME}.lnk"
    DeleteRegKey HKLM "Software\${APP_NAME}"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
SectionEnd
