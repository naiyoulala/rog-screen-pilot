Unicode true
RequestExecutionLevel user
SetCompressor /SOLID lzma
!include "MUI2.nsh"
!include "x64.nsh"
!include "FileFunc.nsh"

!define PRODUCT "ROG Screen Pilot"
!define APP "rog-screen-pilot.exe"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\ROGScreenPilot"
!define VERSION "0.1.0"

Name "${PRODUCT}"
OutFile "..\dist\ROG-Screen-Pilot-${VERSION}-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\ROG Screen Pilot"
BrandingText "${PRODUCT}   /   ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey "LegalCopyright" "© 2026 naiyoulala"
!define MUI_ICON "..\assets\pilot.ico"
!define MUI_UNICON "..\assets\pilot.ico"
!define MUI_WELCOMEPAGE_TITLE "安装 ROG Screen Pilot"
!define MUI_WELCOMEPAGE_TEXT "通过系统托盘调节 ROG XG27UCS 的亮度和对比度。$\r$\n$\r$\n应用将安装到当前用户的程序目录，并在开始菜单中创建快捷方式。$\r$\n$\r$\n安装前请先退出已运行的 ROG Screen Pilot。"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP}"
!define MUI_FINISHPAGE_RUN_PARAMETERS "--show"
!define MUI_FINISHPAGE_RUN_TEXT "打开 ROG Screen Pilot"
!define MUI_FINISHPAGE_TEXT "单击系统托盘中的红色图标即可调节显示器。点击面板外部可收起面板，右键单击图标可退出。"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

!macro CheckRunning
  retry:
  System::Call 'kernel32::OpenEventW(i 0x00100000, i 0, w "Local\ROGScreenPilot.Show") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "请先右键单击托盘图标，退出 ROG Screen Pilot。" /SD IDCANCEL IDRETRY retry
    SetErrorLevel 2
    Abort
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "需要 64 位 Windows。" /SD IDOK
    Abort
  ${EndIf}
  SetShellVarContext current
FunctionEnd

Section "ROG Screen Pilot"
  !insertmacro CheckRunning
  SetOutPath "$INSTDIR"
  File "..\target\release\${APP}"
  File "..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\ROG Screen Pilot.lnk" "$INSTDIR\${APP}" "--show"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${APP}"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  !insertmacro CheckRunning
  Delete "$SMPROGRAMS\ROG Screen Pilot.lnk"
  Delete "$INSTDIR\${APP}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
