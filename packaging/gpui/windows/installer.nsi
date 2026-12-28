; JPCG Windows 安装器（NSIS 3 / Modern UI 2）
; 构建参数（scripts/package-gpui.py 传入）：
;   APP_NAME, PUBLISHER, APP_COPYRIGHT, LICENSE_FILE, VERSION, VERSION_QUAD, ARCH, SOURCE_DIR, DATA_DIR, OUTFILE, ICON_FILE
;
; 设计：
;   - 按用户安装，不需要管理员权限；全部安装到一个可选择的文件夹。
;   - 完成页提供“创建桌面快捷方式”复选框，默认不勾选。
;   - 安装目录布局：jpcg_mowen.exe、jpcg_updater.exe、JPCG.ico、data/、uninstall.exe。
;   - 卸载只删除本安装器管理的文件，不整目录递归删除用户自选目录。

Unicode true

!ifndef APP_NAME
  !error "缺少 APP_NAME"
!endif

!ifndef PUBLISHER
  !error "缺少 PUBLISHER"
!endif
!ifndef APP_COPYRIGHT
  !error "缺少 APP_COPYRIGHT"
!endif
!ifndef VERSION
  !error "缺少 VERSION"
!endif
!ifndef VERSION_QUAD
  !error "缺少 VERSION_QUAD"
!endif
!ifndef ARCH
  !error "缺少 ARCH"
!endif
!ifndef SOURCE_DIR
  !error "缺少 SOURCE_DIR"
!endif
!ifndef DATA_DIR
  !error "缺少 DATA_DIR"
!endif
!ifndef OUTFILE
  !error "缺少 OUTFILE"
!endif
!ifndef ICON_FILE
  !error "缺少 ICON_FILE"
!endif

Name "${APP_NAME} ${VERSION} (${ARCH})"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\JPCG"
InstallDirRegKey HKCU "Software\JPCG" "InstallDir"
RequestExecutionLevel user
BrandingText "${PUBLISHER} · powered by jpcg"
SetCompressor /SOLID lzma

VIProductVersion "${VERSION_QUAD}"
VIAddVersionKey /LANG=2052 "ProductName" "${APP_NAME}"
VIAddVersionKey /LANG=2052 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "FileDescription" "${APP_NAME} 安装器"
VIAddVersionKey /LANG=2052 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=2052 "CompanyName" "${PUBLISHER}"
VIAddVersionKey /LANG=2052 "LegalCopyright" "${APP_COPYRIGHT} · Copyright (C) JPCG contributors"

!include "MUI2.nsh"

!define MUI_ABORTWARNING
!define MUI_ICON "${ICON_FILE}"
!define MUI_UNICON "${ICON_FILE}"
!define MUI_WELCOMEPAGE_TITLE "欢迎安装 ${APP_NAME} ${VERSION}"
!define MUI_FINISHPAGE_TITLE "${APP_NAME} 安装完成"
!define MUI_FINISHPAGE_TEXT "${APP_NAME} ${VERSION} 已安装。\r\n\r\n安装目录：$INSTDIR"
; Modern UI 2 的 SHOWREADME 复选框可绑定自定义函数：最后一步提供一个可选项。
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "在桌面创建 ${APP_NAME} 快捷方式"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION CreateDesktopShortcut

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

Function .onInit
  SetShellVarContext current
FunctionEnd

Function un.onInit
  SetShellVarContext current
FunctionEnd

Section "${APP_NAME} 主程序与运行数据" SecMain
  SetOutPath "$INSTDIR"
  File "${SOURCE_DIR}\jpcg_mowen.exe"
  File "${SOURCE_DIR}\jpcg_updater.exe"
  File "${SOURCE_DIR}\jpcg_engine.dll"
  File "/oname=LICENSE.txt" "${LICENSE_FILE}"
  File "/oname=JPCG.ico" "${ICON_FILE}"

  SetOutPath "$INSTDIR\data"
  File /r "${DATA_DIR}\*.*"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKCU "Software\JPCG" "InstallDir" "$INSTDIR"

  ; 开始菜单快捷方式始终创建；桌面快捷方式仅在完成页勾选时创建。
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\jpcg_mowen.exe" "" "$INSTDIR\jpcg_mowen.exe" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "DisplayIcon" "$INSTDIR\JPCG.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "NoModify" 1
  WriteRegDWORD HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG" "NoRepair" 1
SectionEnd

Function CreateDesktopShortcut
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\jpcg_mowen.exe" "" "$INSTDIR\jpcg_mowen.exe" 0
FunctionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\卸载 ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  Delete "$INSTDIR\jpcg_mowen.exe"
  Delete "$INSTDIR\jpcg_updater.exe"
  Delete "$INSTDIR\jpcg_engine.dll"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\JPCG.ico"
  RMDir /r "$INSTDIR\data"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\JPCG"
  DeleteRegKey HKCU "Software\JPCG"
SectionEnd
