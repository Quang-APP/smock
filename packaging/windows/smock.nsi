; Makes Smock-Setup.exe: installs for one person, without administrator rights.
; /S is silent, as every NSIS installer; /again opens the app afterwards, which is how the app updates itself.
; Use the standard official NSIS bootstrap; the installed program is native x64.
Unicode true
ManifestDPIAware true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
Name "Smock"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Smock"
InstallDirRegKey HKCU "Software\Smock" "Dir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText " "
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Smock"
VIAddVersionKey "FileDescription" "Smock"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "MIT"

!define MUI_ICON "smock.ico"
!define MUI_UNICON "smock.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_FINISHPAGE_RUN "$INSTDIR\smock.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Vietnamese"
LangString Open ${LANG_VIETNAMESE} "Smock đang mở. Hãy đóng app rồi thử lại."
LangString Open ${LANG_ENGLISH} "Smock is running. Close it and try again."
LangString Arch ${LANG_ENGLISH} "Smock requires 64-bit Windows."
LangString Arch ${LANG_VIETNAMESE} "Smock cần Windows 64-bit."

Var Again
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\Smock"

; Waits until the program can be written to, that is until it has ended.
!macro WaitForEnd un
Function ${un}WaitForEnd
  StrCpy $1 0
  ${DoWhile} ${FileExists} "$INSTDIR\smock.exe"
    ClearErrors
    FileOpen $0 "$INSTDIR\smock.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    IntOp $1 $1 + 1
    ${If} $1 > 60
      ${If} ${Silent}
        SetErrorLevel 2
        Quit
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Open)" IDRETRY more
      Quit
      more:
      StrCpy $1 0
    ${EndIf}
    Sleep 250
  ${Loop}
FunctionEnd
!macroend
!insertmacro WaitForEnd ""
!insertmacro WaitForEnd "un."

Function .onInit
  ${IfNot} ${RunningX64}
    SetErrorLevel 1
    IfSilent +2
    MessageBox MB_OK|MB_ICONSTOP "$(Arch)"
    Quit
  ${EndIf}
  SetShellVarContext current
  SetRegView 64
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/again" $1
  ${If} ${Errors}
    StrCpy $Again 0
  ${Else}
    StrCpy $Again 1
  ${EndIf}
FunctionEnd

Section
  SetShellVarContext current
  SetRegView 64
  SetOutPath "$INSTDIR"
  Call WaitForEnd
  ClearErrors
  File "/oname=smock.exe" "${EXE}"
  File "/oname=licenses.txt" "${LICENSES}"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Smock.lnk" "$INSTDIR\smock.exe"
  WriteRegStr HKCU "Software\Smock" "Dir" "$INSTDIR"
  ; Paintings open with a double click; "Open with" offers it for .glb models.
  WriteRegStr HKCU "Software\Classes\.smock" "" "Smock.Painting"
  WriteRegStr HKCU "Software\Classes\Smock.Painting" "" "Smock painting"
  WriteRegStr HKCU "Software\Classes\Smock.Painting\DefaultIcon" "" "$INSTDIR\smock.exe,0"
  WriteRegStr HKCU "Software\Classes\Smock.Painting\shell\open\command" "" '"$INSTDIR\smock.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.glb\OpenWithProgids" "Smock.Painting" ""
  WriteRegStr HKCU "${UN}" "DisplayName" "Smock"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "DisplayIcon" "$INSTDIR\smock.exe"
  WriteRegStr HKCU "${UN}" "Publisher" "Smock"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UN}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UN}" "NoModify" 1
  WriteRegDWORD HKCU "${UN}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UN}" "EstimatedSize" $0
  IfErrors 0 installed
  SetErrorLevel 3
  Abort "Smock could not complete installation."
  installed:
  ${If} $Again == 1
    Exec '"$INSTDIR\smock.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  Call un.WaitForEnd
  Delete "$INSTDIR\smock.exe"
  Delete "$INSTDIR\licenses.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Smock.lnk"
  DeleteRegKey HKCU "Software\Classes\Smock.Painting"
  ReadRegStr $0 HKCU "Software\Classes\.smock" ""
  ${If} $0 == "Smock.Painting"
    DeleteRegValue HKCU "Software\Classes\.smock" ""
    DeleteRegKey /ifempty HKCU "Software\Classes\.smock"
  ${EndIf}
  DeleteRegValue HKCU "Software\Classes\.glb\OpenWithProgids" "Smock.Painting"
  DeleteRegKey HKCU "Software\Smock"
  DeleteRegKey HKCU "${UN}"
SectionEnd
