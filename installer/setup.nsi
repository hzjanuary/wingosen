; NgoSen-Setup-<version>.exe: unpacks a package (tools/package.sh) and runs
; install.ps1, which holds the install logic. Built by tools/build/setup.sh
; with -DVERSION=x.y.z -DPACKAGE=<package folder> -DOUTFILE=<exe> -DICON=<ico>.
; Exit codes are install.ps1's: 0 done, 3010 sign-in needed, 2 refused, 1 failed.

Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
ManifestDPIAware true

!include MUI2.nsh
!include run.nsh

Name "Ngó Sen"
OutFile "${OUTFILE}"
BrandingText "Ngó Sen ${VERSION}"
ShowInstDetails hide

VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "Ngó Sen"
VIAddVersionKey CompanyName "Ngó Sen"
VIAddVersionKey FileDescription "Cài đặt Ngó Sen – bộ gõ tiếng Việt"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright "GNU GPL v3"

Var Done

!define MUI_ICON "${ICON}"
; The app icon on white, 164x314 as MUI expects; drawn from settings/ngosen.ico.
!define MUI_WELCOMEFINISHPAGE_BITMAP sidebar.bmp
!define MUI_WELCOMEPAGE_TITLE "Cài đặt Ngó Sen ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Bộ gõ tiếng Việt cho Windows.$\r$\n$\r$\nWindows có thể hỏi quyền quản trị để cài cho máy này.$\r$\n$\r$\nBấm Cài đặt để bắt đầu."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipFinishOnFailure
!define MUI_FINISHPAGE_TITLE "Đã cài xong Ngó Sen"
!define MUI_FINISHPAGE_TEXT "$Done"
; Shown instead when the reboot flag is set (exit 3010).
!define MUI_FINISHPAGE_TEXT_REBOOT "$Done"
!define MUI_FINISHPAGE_TEXT_REBOOTNOW "Khởi động lại ngay"
!define MUI_FINISHPAGE_TEXT_REBOOTLATER "Để sau, tôi tự khởi động lại hoặc đăng xuất"
; Signing out is enough; restarting is offered, never chosen for the user.
!define MUI_FINISHPAGE_REBOOTLATER_DEFAULT
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "Vietnamese"

!macro PackageFiles
  File /r "${PACKAGE}\*.*"
!macroend

; A failed run stays on the details page, which says why.
Function SkipFinishOnFailure
  ${If} $Done == ""
    Abort
  ${EndIf}
FunctionEnd

Function .onInit
  !insertmacro Require64Bit
  !insertmacro ReadMode
  ${If} $Machine == 1
    SetSilent silent
  ${EndIf}
FunctionEnd

Section
  ${If} $Machine == 1
    ; Asked for by install.ps1 below, run elevated.
    !insertmacro IsElevated
    ${If} $0 = 0
      SetErrorLevel ${EXIT_REFUSED}
      Quit
    ${EndIf}
    !insertmacro Unpack PackageFiles
    !insertmacro RunScript install.ps1 "-Machine -Quiet"
    !insertmacro CleanStage
    SetErrorLevel $0
    Quit
  ${EndIf}

  DetailPrint "Đang cài Ngó Sen…"
  !insertmacro Unpack PackageFiles
  !insertmacro RunScript install.ps1 '-Quiet -Elevator "$EXEPATH"'
  StrCpy $1 $0
  !insertmacro CleanStage
  SetErrorLevel $1
  ${If} $1 = ${EXIT_DONE}
    StrCpy $Done "Bấm Ctrl+Shift (hoặc Win+Space) để đổi giữa tiếng Anh và tiếng Việt.$\r$\n$\r$\nỨng dụng đang mở có thể cần mở lại mới gõ được tiếng Việt."
  ${ElseIf} $1 = ${EXIT_RESTART}
    StrCpy $Done "Windows vừa thêm tiếng Việt vào danh sách ngôn ngữ. Hãy khởi động lại máy (hoặc đăng xuất rồi đăng nhập) một lần.$\r$\n$\r$\nSau đó bấm Ctrl+Shift (hoặc Win+Space) để đổi giữa tiếng Anh và tiếng Việt."
    SetRebootFlag true
  ${Else}
    SetDetailsView show
    ${If} $1 = ${EXIT_REFUSED}
      DetailPrint "Chưa cài, chưa có gì thay đổi. Dòng trên cho biết lý do: thiếu quyền quản trị, máy chưa hỗ trợ, hoặc cần khởi động lại máy rồi cài lại."
    ${Else}
      DetailPrint "Cài không xong (mã $1). Xem các dòng trên để biết lỗi."
    ${EndIf}
    IfSilent +2
      Abort
  ${EndIf}
SectionEnd
