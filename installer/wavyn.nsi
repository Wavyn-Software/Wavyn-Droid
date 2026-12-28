; Installer of Wavyn - Droid (the desktop app in Rust, desktop/, with the server inside). Built by
; scripts/package-desktop.mjs:
;   makensis /DVERSION=x.y.z /DSOURCE=<staging folder> /DOUTFILE=<installer> installer/wavyn.nsi
;
; It installs over the previous version: the same per user folder, registry keys (APP_GUID) and choice of the desktop
; shortcut. The data in %APPDATA%\Wavyn-Droid are kept, also when uninstalling.
;
; The app updates itself through its updater (desktop/src/updater.rs): /S --updated --log, which writes the steps to
; %TEMP%\Wavyn-Droid-update\install.log for the page of the installation (UTF-16 LE). No path in the option: GetOptions
; would cut it at its first "-".
;
; Keep this file in UTF-8 with BOM: without it NSIS reads it as ANSI and the accents come out wrong.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define APP_NAME "Wavyn - Droid"
; The folder of the app: the path chosen always ends with it.
!define APP_FILENAME "Wavyn - Droid"
!define APP_EXE "Wavyn - Droid.exe"
!define PUBLISHER "XtoManuel"
; The GUID of the keys of the app: the existing installations (and their updater) are found by it.
!define APP_GUID "b3fc18d5-6421-4e48-980c-37d26c11e39b"
!define INSTALL_REGISTRY_KEY "Software\${APP_GUID}"
!define UNINSTALL_REGISTRY_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_GUID}"
!define UNINSTALLER "Uninstall ${APP_NAME}.exe"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define STARTUP_APPROVED_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
; The AppUserModelID of the app (desktop/src/winsys.rs).
!define APP_ID "com.xtomanuel.wavyn-droid"

Name "${APP_NAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_FILENAME}"
InstallDirRegKey HKCU "${INSTALL_REGISTRY_KEY}" "InstallLocation"
RequestExecutionLevel user
ShowInstDetails show
ShowUninstDetails show
BrandingText "${APP_NAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "FileDescription" "${APP_NAME}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${PUBLISHER}"

!define MUI_ICON "${SOURCE}\icons\Wavyn-Droid.ico"
!define MUI_UNICON "${SOURCE}\icons\Wavyn-Droid.ico"
!define MUI_ABORTWARNING

; "1" or "0": the choice of the previous installation (checked by default).
Var DesktopShortcut
Var Updated
Var LogFile
Var InstallDirectoryControl
Var InstallDirectoryBrowseButton
Var InstallDirectoryWasFocused

; ── Pages ───────────────────────────────────────────────────────────────────────────────────────────────────────────

Page custom InstallDirectoryPageShow InstallDirectoryPageLeave
!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_FUNCTION StartApp
; The readme checkbox is reused for the desktop shortcut: its state is applied when leaving the page.
!define MUI_FINISHPAGE_SHOWREADME
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Crear un acceso directo en el escritorio"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION FinishPageShortcut
!define MUI_PAGE_CUSTOMFUNCTION_SHOW FinishPageShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE FinishPageLeave
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "Spanish"

; A line of the details list, also in the log of --log.
!macro Log TEXT
  DetailPrint "${TEXT}"
  ${If} $LogFile != ""
    FileOpen $R6 "$LogFile" a
    FileSeek $R6 0 END
    FileWriteUTF16LE $R6 "${TEXT}$\r$\n"
    FileClose $R6
  ${EndIf}
!macroend

; Step above the progress bar (and in the log); the details list below it gets the actions done within the step.
!macro SetStatus TEXT
  SetDetailsPrint textonly
  DetailPrint "${TEXT}"
  SetDetailsPrint listonly
  ${If} $LogFile != ""
    FileOpen $R6 "$LogFile" a
    FileSeek $R6 0 END
    FileWriteUTF16LE $R6 "${TEXT}$\r$\n"
    FileClose $R6
  ${EndIf}
!macroend

; Closes the app (and the processes it opened): it closes by itself after starting an update, so it is given a moment
; before being killed.
!macro CloseApp
  StrCpy $R9 0
  ${Do}
    ; cmd /c removes the first and the last quote of the command: the whole command goes in another pair. CSV: the
    ; table of tasklist cuts the names to 25 characters, and find wouldn't see a longer one.
    nsExec::ExecToStack `"$SYSDIR\cmd.exe" /c ""$SYSDIR\tasklist.exe" /FI "IMAGENAME eq ${APP_EXE}" /NH /FO CSV | "$SYSDIR\find.exe" /I "${APP_EXE}""`
    Pop $R8
    Pop $R7
    ${If} $R8 != 0
      ${ExitDo}
    ${EndIf}
    ${If} $R9 >= 6
      !insertmacro Log "Cerrando Wavyn..."
      nsExec::ExecToStack `"$SYSDIR\taskkill.exe" /F /T /IM "${APP_EXE}"`
      Pop $R8
      Pop $R7
      Sleep 1000
      ${ExitDo}
    ${EndIf}
    IntOp $R9 $R9 + 1
    Sleep 500
  ${Loop}
!macroend

; Deletes a folder listing only the action: RMDir /r would print every deleted file.
!macro RemoveDirectory DIR DESCRIPTION
  ${If} ${FileExists} "${DIR}\*.*"
    !insertmacro Log "Eliminando ${DESCRIPTION}..."
    SetDetailsPrint none
    RMDir /r "${DIR}"
    SetDetailsPrint listonly
  ${EndIf}
!macroend

; Pushes "1" when $INSTDIR is a folder of the app (named as it), "0" when not.
!macro IsAppFolderFunction PREFIX
  Function ${PREFIX}IsAppFolder
    Push $1
    Push $2
    ${GetFileName} "$INSTDIR" $1
    System::Call 'KERNEL32::lstrcmpiW(w "$1", w "${APP_FILENAME}")i.r2'
    ${If} $2 == 0
      StrCpy $1 "1"
    ${Else}
      StrCpy $1 "0"
    ${EndIf}
    Pop $2
    Exch $1
  FunctionEnd
!macroend
!insertmacro IsAppFolderFunction ""
!insertmacro IsAppFolderFunction "un."

Function .onInit
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "--updated" $R1
  ${IfNot} ${Errors}
    StrCpy $Updated "1"
  ${EndIf}
  ClearErrors
  ${GetOptions} $R0 "--log" $R1
  ${If} ${Errors}
    StrCpy $LogFile ""
  ${Else}
    ; A new log, with its BOM
    StrCpy $LogFile "$TEMP\Wavyn-Droid-update\install.log"
    CreateDirectory "$TEMP\Wavyn-Droid-update"
    FileOpen $R6 "$LogFile" w
    FileWriteUTF16LE /BOM $R6 ""
    FileClose $R6
  ${EndIf}
  ReadRegStr $DesktopShortcut HKCU "${INSTALL_REGISTRY_KEY}" "WavynDesktopShortcut"
FunctionEnd

Section "Install"
  !insertmacro SetStatus "Paso 1/5: Cerrando Wavyn..."
  !insertmacro CloseApp
  !insertmacro Log "Wavyn no está en ejecución."

  !insertmacro SetStatus "Paso 2/5: Preparando la instalación..."
  DetailPrint "Carpeta de instalación: $INSTDIR"
  ; Out of $INSTDIR, so its files can be deleted
  SetOutPath $TEMP

  !insertmacro SetStatus "Paso 3/5: Borrando archivos antiguos..."
  !insertmacro RemoveDirectory "$INSTDIR\web" "la página de la versión anterior"
  !insertmacro RemoveDirectory "$INSTDIR\icons" "los iconos de la versión anterior"
  ; The loose files (DLLs, the exe...), only in the folder of the app: never in another one
  Call IsAppFolder
  Pop $0
  ${If} $0 == "1"
    SetDetailsPrint none
    Delete "$INSTDIR\*.*"
    SetDetailsPrint listonly
  ${Else}
    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\${UNINSTALLER}"
  ${EndIf}

  !insertmacro SetStatus "Paso 4/5: Copiando archivos de Wavyn..."
  !insertmacro Log "Copiando la aplicación, la página y los iconos..."
  SetOverwrite on
  SetOutPath "$INSTDIR"
  File "${SOURCE}\${APP_EXE}"
  SetOutPath "$INSTDIR\web"
  File /r "${SOURCE}\web\*.*"
  SetOutPath "$INSTDIR\icons"
  File /r "${SOURCE}\icons\*.*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\${UNINSTALLER}"
  !insertmacro Log "Archivos copiados."

  !insertmacro SetStatus "Paso 5/5: Actualizando configuración y accesos directos..."
  ; The keys are written again from scratch, without the values of previous versions ($DesktopShortcut is already read)
  DeleteRegKey HKCU "${INSTALL_REGISTRY_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_REGISTRY_KEY}"
  WriteRegStr HKCU "${INSTALL_REGISTRY_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "DisplayName" "${APP_NAME} ${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "UninstallString" '"$INSTDIR\${UNINSTALLER}"'
  WriteRegStr HKCU "${UNINSTALL_REGISTRY_KEY}" "QuietUninstallString" '"$INSTDIR\${UNINSTALLER}" /S'
  WriteRegDWORD HKCU "${UNINSTALL_REGISTRY_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REGISTRY_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_REGISTRY_KEY}" "EstimatedSize" "$0"

  CreateShortCut "$SMPROGRAMS\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  ; The finish page can change it; the silent installations keep the previous choice
  ${If} $DesktopShortcut == "0"
    Delete "$DESKTOP\${APP_NAME}.lnk"
    !insertmacro Log "Acceso directo del escritorio no creado."
  ${Else}
    StrCpy $DesktopShortcut "1"
    CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
    !insertmacro Log "Acceso directo del escritorio actualizado."
  ${EndIf}
  WriteRegStr HKCU "${INSTALL_REGISTRY_KEY}" "WavynDesktopShortcut" "$DesktopShortcut"
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'

  !insertmacro Log "Instalación de la v${VERSION} completada."
SectionEnd

; ── Finish page ─────────────────────────────────────────────────────────────────────────────────────────────────────

Function StartApp
  Exec '"$INSTDIR\${APP_EXE}"'
FunctionEnd

Function FinishPageShow
  ${If} $DesktopShortcut == "0"
    ${NSD_Uncheck} $mui.FinishPage.ShowReadme
  ${Else}
    ${NSD_Check} $mui.FinishPage.ShowReadme
  ${EndIf}
FunctionEnd

; Applied in FinishPageLeave, also when the checkbox is unchecked.
Function FinishPageShortcut
FunctionEnd

Function FinishPageLeave
  ${NSD_GetState} $mui.FinishPage.ShowReadme $0
  ${If} $0 == ${BST_CHECKED}
    StrCpy $DesktopShortcut "1"
    ${IfNot} ${FileExists} "$DESKTOP\${APP_NAME}.lnk"
      CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
    ${EndIf}
  ${Else}
    StrCpy $DesktopShortcut "0"
    Delete "$DESKTOP\${APP_NAME}.lnk"
  ${EndIf}
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
  WriteRegStr HKCU "${INSTALL_REGISTRY_KEY}" "WavynDesktopShortcut" "$DesktopShortcut"
FunctionEnd

; ── Installation folder ─────────────────────────────────────────────────────────────────────────────────────────────

Function NormalizeInstallDirectory
  Exch $0
  Push $1
  Push $2

  ; GetFullPathName of NSIS empties the path when the folder doesn't exist yet; the Win32 API doesn't need it.
  System::Call 'KERNEL32::GetFullPathNameW(w r0, i ${NSIS_MAX_STRLEN}, w .r1, p 0) i.r2'
  ${If} $2 > 0
  ${AndIf} $2 < ${NSIS_MAX_STRLEN}
    StrCpy $0 $1
  ${EndIf}

  ; Trailing backslashes ("C:\") would duplicate the separator when appending the app folder.
  ${Do}
    StrCpy $1 $0 1 -1
    ${If} $1 != "\"
      ${ExitDo}
    ${EndIf}
    StrCpy $0 $0 -1
  ${Loop}

  ${GetFileName} "$0" $1
  System::Call 'KERNEL32::lstrcmpiW(w "$1", w "${APP_FILENAME}")i.r2'
  ${If} $2 <> 0
    StrCpy $0 "$0\${APP_FILENAME}"
  ${EndIf}

  Pop $2
  Pop $1
  Exch $0
FunctionEnd

Function InstallDirectoryBrowse
  ${NSD_GetText} $InstallDirectoryControl $0
  ${GetFileName} "$0" $1
  System::Call 'KERNEL32::lstrcmpiW(w "$1", w "${APP_FILENAME}")i.r2'
  ${If} $2 == 0
    ${GetParent} "$0" $0
  ${EndIf}

  nsDialogs::SelectFolderDialog "Selecciona la carpeta donde se instalará ${APP_NAME}" "$0"
  Pop $0
  ${If} $0 == "error"
  ${OrIf} $0 == ""
    Return
  ${EndIf}

  Push $0
  Call NormalizeInstallDirectory
  Pop $0
  ${NSD_SetText} $InstallDirectoryControl "$0"
FunctionEnd

Function CompleteInstallDirectory
  ${NSD_GetText} $InstallDirectoryControl $0
  ${If} $0 == ""
    Return
  ${EndIf}
  Push $0
  Call NormalizeInstallDirectory
  Pop $0
  ${NSD_SetText} $InstallDirectoryControl "$0"
FunctionEnd

Function InstallDirectoryFocusTimer
  Push $0
  System::Call 'user32::GetFocus() i.r0'
  ${If} $0 == $InstallDirectoryControl
    StrCpy $InstallDirectoryWasFocused "true"
  ${ElseIf} $InstallDirectoryWasFocused == "true"
    StrCpy $InstallDirectoryWasFocused "false"
    Call CompleteInstallDirectory
  ${EndIf}
  Pop $0
FunctionEnd

Function InstallDirectoryPageShow
  ; Updating keeps the folder of the installation
  ${If} $Updated == "1"
    Abort
  ${EndIf}

  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}

  ${NSD_CreateLabel} 0 0 100% 18u "Elige una carpeta base. La ruta final incluirá ${APP_FILENAME} al final:"
  Pop $0
  ${NSD_CreateText} 0 24u 78% 14u "$INSTDIR"
  Pop $InstallDirectoryControl
  ${NSD_CreateButton} 80% 24u 20% 14u "Examinar..."
  Pop $InstallDirectoryBrowseButton
  ${NSD_OnClick} $InstallDirectoryBrowseButton InstallDirectoryBrowse
  ${NSD_CreateLabel} 0 48u 100% 18u "La ruta final se completará automáticamente al salir del campo."
  Pop $0

  StrCpy $InstallDirectoryWasFocused "true"
  ${NSD_SetFocus} $InstallDirectoryControl
  ${NSD_CreateTimer} InstallDirectoryFocusTimer 100
  nsDialogs::Show
FunctionEnd

Function InstallDirectoryPageLeave
  ${NSD_KillTimer} InstallDirectoryFocusTimer
  Call CompleteInstallDirectory
  ${NSD_GetText} $InstallDirectoryControl $0
  ${If} $0 == ""
    MessageBox MB_ICONEXCLAMATION "Selecciona una carpeta para instalar ${APP_NAME}."
    Abort
  ${EndIf}
  Push $0
  Call NormalizeInstallDirectory
  Pop $0
  StrCpy $INSTDIR "$0"
FunctionEnd

; ── Uninstaller ─────────────────────────────────────────────────────────────────────────────────────────────────────

Section "Uninstall"
  !insertmacro SetStatus "Paso 1/3: Cerrando Wavyn..."
  !insertmacro CloseApp

  !insertmacro SetStatus "Paso 2/3: Eliminando archivos..."
  SetOutPath $TEMP
  Call un.IsAppFolder
  Pop $0
  ${If} $0 == "1"
    !insertmacro RemoveDirectory "$INSTDIR" "los archivos de la aplicación"
  ${Else}
    ; Not a folder of its own: only what the installer copied
    !insertmacro RemoveDirectory "$INSTDIR\web" "la página"
    !insertmacro RemoveDirectory "$INSTDIR\icons" "los iconos"
    Delete "$INSTDIR\${APP_EXE}"
    Delete "$INSTDIR\${UNINSTALLER}"
    RMDir "$INSTDIR"
  ${EndIf}
  DetailPrint "Carpeta eliminada: $INSTDIR"

  !insertmacro SetStatus "Paso 3/3: Eliminando accesos directos y registro..."
  Delete "$SMPROGRAMS\${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
  DeleteRegKey HKCU "${UNINSTALL_REGISTRY_KEY}"
  DeleteRegKey HKCU "${INSTALL_REGISTRY_KEY}"
  DeleteRegValue HKCU "${RUN_KEY}" "${APP_NAME}"
  DeleteRegValue HKCU "${STARTUP_APPROVED_KEY}" "${APP_NAME}"
  DeleteRegKey HKCU "Software\Classes\wavyn-droid"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\${APP_ID}"
SectionEnd
