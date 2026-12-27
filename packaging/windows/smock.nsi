; Makes Smock-Setup.exe: installs for one person, without administrator rights.
; /S is silent, as every NSIS installer; /again opens the app afterwards, which is how the app updates itself.
Target amd64-unicode
ManifestDPIAware true
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"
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
!insertmacro MUI_LANGUAGE "Vietnamese"
!insertmacro MUI_LANGUAGE "English"
LangString Open ${LANG_VIETNAMESE} "Smock đang mở. Hãy đóng app rồi thử lại."
LangString Open ${LANG_ENGLISH} "Smock is running. Close it and try again."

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
  SetOutPath "$INSTDIR"
  Call WaitForEnd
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
  ${If} $Again == 1
    Exec '"$INSTDIR\smock.exe"'
  ${EndIf}
SectionEnd

Section "Uninstall"
  Call un.WaitForEnd
  Delete "$INSTDIR\smock.exe"
  Delete "$INSTDIR\licenses.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Smock.lnk"
  DeleteRegKey HKCU "Software\Classes\Smock.Painting"
  DeleteRegKey HKCU "Software\Classes\.smock"
  DeleteRegValue HKCU "Software\Classes\.glb\OpenWithProgids" "Smock.Painting"
  DeleteRegKey HKCU "Software\Smock"
  DeleteRegKey HKCU "${UN}"
SectionEnd
