; OUA Windows NSIS 安装钩子：安装后把 oua.cmd 包装脚本放进 $INSTDIR\bin 并加入系统 PATH，
; 卸载时移除。保留与 Electron 版一致的命令行体验（oua <命令>）。

!include "LogicLib.nsh"
!include "WinMessages.nsh"
!include "StrFunc.nsh"

!insertmacro FUNCTION_STRING_StrStr
!insertmacro FUNCTION_STRING_UnStrRep

!define OUA_ENV_KEY "SYSTEM\CurrentControlSet\Control\Session Manager\Environment"
!define OUA_BIN_DIR "$INSTDIR\bin"

; 广播环境变量变更，通知已运行的资源管理器刷新 PATH
!macro ouaBroadcastEnvChange
  SendMessage ${HWND_BROADCAST} ${WM_WININICHANGE} 0 "STR:Environment" /TIMEOUT=5000
!macroend

!macro NSIS_HOOK_POSTINSTALL
  CreateDirectory "${OUA_BIN_DIR}"
  FileOpen $4 "${OUA_BIN_DIR}\oua.cmd" w
  FileWrite $4 "@echo off$\r$\n"
  FileWrite $4 'rem OUA CLI wrapper: forwards "oua <command>" to the app executable.$\r$\n'
  FileWrite $4 "rem A .cmd wrapper makes PowerShell wait for completion and return the exit code.$\r$\n"
  FileWrite $4 '"%~dp0..\oua.exe" %*$\r$\n'
  FileClose $4

  ReadRegStr $0 HKLM "${OUA_ENV_KEY}" "Path"
  ${StrStr} $1 "$0" "${OUA_BIN_DIR}"
  ${If} $1 == ""
    ${If} $0 == ""
      WriteRegExpandStr HKLM "${OUA_ENV_KEY}" "Path" "${OUA_BIN_DIR}"
    ${Else}
      WriteRegExpandStr HKLM "${OUA_ENV_KEY}" "Path" "$0;${OUA_BIN_DIR}"
    ${EndIf}
    !insertmacro ouaBroadcastEnvChange
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  Delete "${OUA_BIN_DIR}\oua.cmd"
  RMDir "${OUA_BIN_DIR}"

  ReadRegStr $0 HKLM "${OUA_ENV_KEY}" "Path"
  ${UnStrRep} $1 "$0" ";${OUA_BIN_DIR}" ""
  ${UnStrRep} $2 "$1" "${OUA_BIN_DIR};" ""
  ${UnStrRep} $3 "$2" "${OUA_BIN_DIR}" ""
  ${If} $3 != $0
    WriteRegExpandStr HKLM "${OUA_ENV_KEY}" "Path" "$3"
    !insertmacro ouaBroadcastEnvChange
  ${EndIf}
!macroend
