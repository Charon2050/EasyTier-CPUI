; EasyTier CPUI Windows Installer (NSIS MUI2, Simplified Chinese + English)
Unicode true

!ifndef APP_VERSION
  !define APP_VERSION "2.7.2"
!endif
!ifndef APP_ARCH
  !define APP_ARCH "x86_64"
!endif
!ifndef EXE_PATH
  !define EXE_PATH "..\..\target\release\easytier-gui.exe"
!endif
!ifndef WINTUN_PATH
  !define WINTUN_PATH "..\..\easytier\third_party\x86_64\wintun.dll"
!endif
!ifndef PACKET_PATH
  !define PACKET_PATH "..\..\easytier\third_party\x86_64\Packet.dll"
!endif
!ifndef ICON_PATH
  !define ICON_PATH "..\icons\icon.ico"
!endif
!ifndef LICENSE_PATH
  !define LICENSE_PATH "..\..\LICENSE"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "..\..\release-packages\easytier-cpui-windows-${APP_ARCH}-setup.exe"
!endif

!define APP_NAME "EasyTier"
!define APP_PUBLISHER "EasyTier"
!define APP_URL "https://github.com/Charon2050/EasyTier-CPUI"
!define APP_EXE "easytier-gui.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\EasyTierCPUI"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$PROGRAMFILES64\EasyTier"
InstallDirRegKey HKLM "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "x64.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON_PATH}"
!define MUI_UNICON "${ICON_PATH}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "$(STR_LAUNCH)"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${LICENSE_PATH}"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "SimpChinese"
!insertmacro MUI_LANGUAGE "English"

LangString STR_SEC_MAIN ${LANG_SIMPCHINESE} "EasyTier 主程序（必选）"
LangString STR_SEC_MAIN ${LANG_ENGLISH} "EasyTier Core Application (Required)"
LangString STR_SEC_DESKTOP ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString STR_SEC_DESKTOP ${LANG_ENGLISH} "Create Desktop Shortcut"
LangString STR_LAUNCH ${LANG_SIMPCHINESE} "立即启动 EasyTier"
LangString STR_LAUNCH ${LANG_ENGLISH} "Launch EasyTier"
LangString STR_UNINSTALL ${LANG_SIMPCHINESE} "卸载 EasyTier"
LangString STR_UNINSTALL ${LANG_ENGLISH} "Uninstall EasyTier"

Function .onInit
  !insertmacro MUI_LANGDLL_DISPLAY
FunctionEnd

Section "$(STR_SEC_MAIN)" SecMain
  SectionIn RO
  SetShellVarContext all
  SetOutPath "$INSTDIR"

  ; Terminate running GUI before upgrading
  nsExec::ExecToStack 'taskkill /F /IM ${APP_EXE}'
  Pop $0
  Pop $1

  File "/oname=${APP_EXE}" "${EXE_PATH}"
  File "/oname=wintun.dll" "${WINTUN_PATH}"
  File "/oname=Packet.dll" "${PACKET_PATH}"
  File "/oname=LICENSE" "${LICENSE_PATH}"

  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Start Menu shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\$(STR_UNINSTALL).lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0

  ; Add/Remove Programs registration
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKLM "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKLM "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKLM "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "$(STR_SEC_DESKTOP)" SecDesktop
  SetShellVarContext all
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

Section "Uninstall"
  SetShellVarContext all
  nsExec::ExecToStack 'taskkill /F /IM ${APP_EXE}'
  Pop $0
  Pop $1

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\wintun.dll"
  Delete "$INSTDIR\Packet.dll"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"

  DeleteRegKey HKLM "${UNINST_KEY}"
SectionEnd
