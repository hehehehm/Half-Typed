Unicode true
!ifndef VERSION
  !define VERSION "0.5.0"
!endif
!ifndef SRCEXE
  !define SRCEXE "Typed.exe"
!endif
!ifndef OUTFILE
  !define OUTFILE "Typed-setup.exe"
!endif

Name "Typed ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$PROGRAMFILES64\Typed"
InstallDirRegKey HKLM "Software\Typed" "InstallDir"
RequestExecutionLevel highest
SetCompressor /SOLID lzma
Icon "../../half-typed-src/assets/typed.ico"
UninstallIcon "../../half-typed-src/assets/typed.ico"
BrandingText "Typed ${VERSION}"

!include "MUI2.nsh"
!include "Sections.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Typed.exe"
!define MUI_FINISHPAGE_RUN_PARAMETERS "gui"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "English"

Var IsAdmin
Var UninstRoot

Function .onInit
  StrCpy $IsAdmin 0
  UserInfo::GetAccountType
  Pop $0
  ${If} $0 == "Admin"
    StrCpy $IsAdmin 1
  ${EndIf}
  ${If} $IsAdmin == 1
    SetShellVarContext all
    StrCpy $INSTDIR "$PROGRAMFILES64\Typed"
  ${Else}
    SetShellVarContext current
    StrCpy $INSTDIR "$LOCALAPPDATA\Typed"
  ${EndIf}
FunctionEnd

Function un.onInit
  StrCpy $IsAdmin 0
  UserInfo::GetAccountType
  Pop $0
  ${If} $0 == "Admin"
    StrCpy $IsAdmin 1
  ${EndIf}
  ReadRegStr $UninstRoot HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "UninstallString"
  ${If} $UninstRoot != ""
    SetShellVarContext all
  ${Else}
    SetShellVarContext current
  ${EndIf}
FunctionEnd

Section "Typed" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "/oname=Typed.exe" "${SRCEXE}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Typed"
  CreateShortcut "$SMPROGRAMS\Typed\Typed.lnk" "$INSTDIR\Typed.exe" "gui" "$INSTDIR\Typed.exe" 0
  CreateShortcut "$SMPROGRAMS\Typed\Удалить Typed.lnk" "$INSTDIR\Uninstall.exe"
  nsExec::ExecToLog '"$INSTDIR\Typed.exe" set-aumid "$SMPROGRAMS\Typed\Typed.lnk"'
  ${If} $IsAdmin == 1
  WriteRegStr HKLM "Software\Typed" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayName" "Typed ${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "Publisher" "Typed"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayIcon" "$INSTDIR\Typed.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "NoRepair" 1
  ${Else}
  WriteRegStr HKCU "Software\Typed" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayName" "Typed ${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "Publisher" "Typed"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "DisplayIcon" "$INSTDIR\Typed.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed" "NoRepair" 1
  ${EndIf}
SectionEnd

Section "Значок на рабочем столе" SecDesktop
  CreateShortcut "$DESKTOP\Typed.lnk" "$INSTDIR\Typed.exe" "gui" "$INSTDIR\Typed.exe" 0
  nsExec::ExecToLog '"$INSTDIR\Typed.exe" set-aumid "$DESKTOP\Typed.lnk"'
SectionEnd

Section /o "Запускать Typed при входе в Windows" SecAuto
  CreateShortcut "$SMSTARTUP\Typed.lnk" "$INSTDIR\Typed.exe" "" "$INSTDIR\Typed.exe" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Программа Typed и средство удаления."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Создать значок Typed на рабочем столе."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAuto} "Автоматически запускать Typed при входе в Windows."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  nsExec::ExecToLog 'taskkill /F /IM Typed.exe /T'
  Delete "$INSTDIR\Typed.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Typed\Typed.lnk"
  Delete "$SMPROGRAMS\Typed\Удалить Typed.lnk"
  RMDir "$SMPROGRAMS\Typed"
  Delete "$DESKTOP\Typed.lnk"
  Delete "$SMSTARTUP\Typed.lnk"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed"
  DeleteRegKey HKLM "Software\Typed"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Typed"
  DeleteRegKey HKCU "Software\Typed"
SectionEnd
