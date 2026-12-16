; Shared by setup.nsi and uninstaller.nsi: they unpack the scripts and run
; them, and keep none of the install logic themselves.

!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh

; Where an elevated run unpacks its scripts: under Program Files, which only
; administrators write. The user's temporary folder is never used elevated:
; anything running as the user could change a script there before it runs.
!define STAGE "$PROGRAMFILES64\NgoSen Setup"

; The exit codes of install.ps1 and uninstall.ps1.
!define EXIT_DONE 0
!define EXIT_FAILED 1
!define EXIT_REFUSED 2
!define EXIT_RESTART 3010

Var Machine
Var Stage

; Sets $Machine to 1 for "/machine", the elevated run the script asks for.
!macro ReadMode
  StrCpy $Machine 0
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/machine" $R1
  ${IfNot} ${Errors}
    StrCpy $Machine 1
  ${EndIf}
!macroend

; Refuses 32-bit Windows before anything changes. The scripts check the rest
; (ARM64, the Windows version, .NET).
!macro Require64Bit
  ${IfNot} ${RunningX64}
    IfSilent +2
      MessageBox MB_ICONSTOP "Ngó Sen cần Windows 64-bit. Chưa có gì thay đổi."
    SetErrorLevel ${EXIT_REFUSED}
    Quit
  ${EndIf}
!macroend

; $0: 1 when this process runs elevated.
!macro IsElevated
  System::Call 'shell32::IsUserAnAdmin() i .r0'
!macroend

; Unpacks the scripts into $Stage: ${STAGE} when elevated, else the plugins
; folder. FILES is a macro that runs the File commands.
!macro Unpack FILES
  !insertmacro IsElevated
  ${If} $0 <> 0
    StrCpy $Stage "${STAGE}"
    RMDir /r "$Stage"
    CreateDirectory "$Stage"
  ${Else}
    InitPluginsDir
    StrCpy $Stage "$PLUGINSDIR\files"
  ${EndIf}
  SetOutPath "$Stage"
  !insertmacro ${FILES}
!macroend

; Runs SCRIPT from $Stage with ARGS through 64-bit PowerShell and leaves its
; exit code in $0. This program is 32-bit: System32 would give the 32-bit
; PowerShell, which installs into the wrong Program Files and registry view.
!macro RunScript SCRIPT ARGS
  nsExec::ExecToLog '"$WINDIR\Sysnative\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "$Stage\${SCRIPT}" ${ARGS}'
  Pop $0
  ${If} $0 == "error"
  ${OrIf} $0 == "timeout"
    DetailPrint "PowerShell could not run: $0"
    StrCpy $0 ${EXIT_FAILED}
  ${EndIf}
!macroend

; Removes the elevated staging folder.
!macro CleanStage
  ${If} $Stage == "${STAGE}"
    SetOutPath "$TEMP"
    RMDir /r "$Stage"
  ${EndIf}
!macroend
