; Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).
!include "MUI2.nsh"

Name "MexDex Gesture Deck"
OutFile "..\..\dist\MexDex-Setup-x86_64.exe"
InstallDir "$LOCALAPPDATA\Programs\MexDex"
InstallDirRegKey HKCU "Software\MexDex" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "mexdex.ico"
UninstallIcon "mexdex.ico"

!define MUI_ICON "mexdex.ico"
!define MUI_UNICON "mexdex.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\mexdex.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "MexDex Desktop" SecMain
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File "..\..\target\x86_64-pc-windows-gnu\release\mexdex.exe"
    File "mexdex.ico"
    File "..\..\MexDex_Firmware.ino"
    File "..\..\LICENSE"
    File "..\..\README.md"

    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKCU "Software\MexDex" "InstallDir" "$INSTDIR"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex" "DisplayName" "MexDex Gesture Deck"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex" "DisplayIcon" "$INSTDIR\mexdex.ico"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex" "DisplayVersion" "1.2.0"
    WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex" "Publisher" "Vikalp Sharma"

    ; Start Menu .lnk shortcuts
    CreateDirectory "$SMPROGRAMS\MexDex"
    CreateShortcut "$SMPROGRAMS\MexDex\MexDex.lnk" "$INSTDIR\mexdex.exe" "" "$INSTDIR\mexdex.ico" 0 SW_SHOWNORMAL "" "MexDex Gesture Deck Controller"
    CreateShortcut "$SMPROGRAMS\MexDex\Uninstall MexDex.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

    ; Desktop .lnk shortcut
    CreateShortcut "$DESKTOP\MexDex.lnk" "$INSTDIR\mexdex.exe" "" "$INSTDIR\mexdex.ico" 0 SW_SHOWNORMAL "" "MexDex Gesture Deck Controller"
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    Delete "$DESKTOP\MexDex.lnk"
    Delete "$SMPROGRAMS\MexDex\MexDex.lnk"
    Delete "$SMPROGRAMS\MexDex\Uninstall MexDex.lnk"
    RMDir "$SMPROGRAMS\MexDex"
    Delete "$INSTDIR\mexdex.exe"
    Delete "$INSTDIR\mexdex.ico"
    Delete "$INSTDIR\MexDex_Firmware.ino"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\MexDex"
    DeleteRegKey HKCU "Software\MexDex"
SectionEnd
