; Blobi's installer: for this user only, so it never asks for an administrator.
; build.ps1 calls it with VERSION, FILES (a folder with everything to install), ASSETS and OUT.
; TEST builds one under other names, which can be tried beside a real Blobi.
;
;   /S  silent    /P  only a progress bar    /R  start Blobi after /P    /UPDATE  an update
;   /D=FOLDER, last, installs there

Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!include x64.nsh

!ifdef TEST
  !define NAME "Blobi Test"
  !define KEY "com.devezio.desknotch.test"
!else
  !define NAME "Blobi"
  ; electron-builder's name for com.devezio.desknotch: an upgrade takes over its entry in Settings.
  !define KEY "7c11f030-c6a1-5f98-8aa6-2f0e85c472bf"
!endif
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${KEY}"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define APP_ID "com.devezio.desknotch"

Name "${NAME}"
BrandingText "${NAME} ${VERSION}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "${UNINSTALL}" "InstallLocation"

VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "Blobi"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey FileDescription "Blobi Setup"
VIAddVersionKey CompanyName "Devezio.tech"
VIAddVersionKey LegalCopyright "Copyright © 2026 Devezio.tech"

Var Passive
Var Restart
Var Update
!ifndef TEST
  Var Old
!endif

!define MUI_ICON "${ASSETS}\icon.ico"
!define MUI_UNICON "${ASSETS}\icon.ico"
!define MUI_ABORTWARNING
!define MUI_CUSTOMFUNCTION_ABORT onAbort

!define MUI_PAGE_CUSTOMFUNCTION_PRE skipWhenPassive
!insertmacro MUI_PAGE_LICENSE "${ASSETS}\license.txt"
!define MUI_PAGE_CUSTOMFUNCTION_PRE skipWhenPassive
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Blobi.exe"
!define MUI_PAGE_CUSTOMFUNCTION_PRE skipWhenPassive
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_COMPONENTS
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function onAbort
FunctionEnd

Function skipWhenPassive
  ${If} $Passive == 1
    Abort
  ${EndIf}
FunctionEnd

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "Blobi needs a 64-bit Windows." /SD IDOK
    Abort
  ${EndIf}
  SetRegView 64
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/P" $1
  ${IfNot} ${Errors}
    StrCpy $Passive 1
    SetAutoClose true
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/R" $1
  ${IfNot} ${Errors}
    StrCpy $Restart 1
  ${EndIf}
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $Update 1
  ${EndIf}
  ClearErrors
FunctionEnd

!ifndef TEST
; The Electron version, for one user or for everyone: two Blobis would both sit at the top of the
; screen. Its uninstaller leaves the settings, which this version goes on with.
!macro removeOld ROOT VERB
  ReadRegStr $0 ${ROOT} "${UNINSTALL}" "UninstallString"
  ${If} $0 != ""
    ; "C:\...\Uninstall Blobi.exe" /allusers
    StrCpy $1 $0 1
    ${If} $1 == '"'
      StrCpy $0 $0 "" 1
      StrCpy $2 0
      ${Do}
        StrCpy $1 $0 1 $2
        ${If} $1 == '"'
        ${OrIf} $1 == ""
          ${ExitDo}
        ${EndIf}
        IntOp $2 $2 + 1
      ${Loop}
      IntOp $3 $2 + 1
      StrCpy $4 $0 "" $3
      StrCpy $0 $0 $2
    ${EndIf}
    ${GetParent} $0 $Old
    ${If} ${FileExists} "$Old\resources\app.asar"
      ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "An earlier version of Blobi is installed. Remove it now? Your settings, notes and tasks are kept." /SD IDNO IDYES`
        DetailPrint "Removing the earlier version"
        ClearErrors
        ExecShellWait ${VERB} "$0" "$4 /S"
        ; An error: it did not start, as when the administrator prompt was declined.
        ${IfNot} ${Errors}
          ; It goes on by itself, from a copy in another folder.
          StrCpy $2 0
          ${Do}
            ${IfNot} ${FileExists} "$Old\resources\app.asar"
            ${OrIf} $2 >= 120
              ${ExitDo}
            ${EndIf}
            Sleep 500
            IntOp $2 $2 + 1
          ${Loop}
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
!endif

!macro quitBlobi EXE
  ${Do}
    ; An exe that is gone cannot be running either.
    StrCpy $0 0
    ExecWait '"${EXE}" --quit' $0
    ${If} $0 == 0
      ${ExitDo}
    ${EndIf}
    ${IfNot} ${Cmd} `MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Blobi is still running. Quit it from its icon beside the clock, then try again." /SD IDCANCEL IDRETRY`
      Abort "Blobi is still running."
    ${EndIf}
  ${Loop}
!macroend

Section "Blobi"
  InitPluginsDir
!ifndef TEST
  SetOutPath "$PLUGINSDIR"
  File "${FILES}\Blobi.exe"
  !insertmacro quitBlobi "$PLUGINSDIR\Blobi.exe"
  !insertmacro removeOld HKCU "open"
  !insertmacro removeOld HKLM "runas"
!endif
  SetOutPath "$INSTDIR"
  ClearErrors
  File /r "${FILES}\*.*"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "Blobi's files could not be written to $INSTDIR." /SD IDOK
    SetErrorLevel 2
    Abort "Blobi's files could not be written."
  ${EndIf}
  WriteUninstaller "$INSTDIR\Uninstall ${NAME}.exe"

  CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\Blobi.exe"
  ; An update does not bring back one the user threw away.
  ${If} $Update != 1
    CreateShortCut "$DESKTOP\${NAME}.lnk" "$INSTDIR\Blobi.exe"
  ${EndIf}

  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\Blobi.exe,0"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "Devezio.tech"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall ${NAME}.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall ${NAME}.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  ${If} $Restart == 1
    Exec '"$INSTDIR\Blobi.exe"'
  ${EndIf}
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

Section "un.Blobi" unBlobi
  SectionIn RO
!ifndef TEST
  !insertmacro quitBlobi "$INSTDIR\Blobi.exe"
  ; Claude Code and Cursor would go on calling a Blobi that is gone.
  ExecWait '"$INSTDIR\Blobi.exe" --unhook'
!endif
  Delete "$INSTDIR\Blobi.exe"
  Delete "$INSTDIR\blobi-hook.exe"
  Delete "$INSTDIR\license.txt"
  Delete "$INSTDIR\bin\cloudflared.exe"
  RMDir "$INSTDIR\bin"
  Delete "$INSTDIR\Uninstall ${NAME}.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  ; Only an entry that starts this copy.
  ReadRegStr $0 HKCU "${RUN}" "${APP_ID}"
  ${If} $0 == '"$INSTDIR\Blobi.exe"'
    DeleteRegValue HKCU "${RUN}" "${APP_ID}"
  ${EndIf}
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd

Section /o "un.My settings, notes and tasks" unData
!ifdef TEST
  RMDir /r "$INSTDIR data"
!else
  RMDir /r "$APPDATA\Blobi"
!endif
SectionEnd

!insertmacro MUI_UNFUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${unBlobi} "The program and its shortcuts."
  !insertmacro MUI_DESCRIPTION_TEXT ${unData} "Everything Blobi remembers on this PC. It cannot be brought back."
!insertmacro MUI_UNFUNCTION_DESCRIPTION_END
