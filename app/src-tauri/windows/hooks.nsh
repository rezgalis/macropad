; SPDX-License-Identifier: GPL-3.0-or-later
; Tauri NSIS installer hooks (tauri.conf.json bundle.windows.nsis.installerHooks).

!macro NSIS_HOOK_POSTUNINSTALL
  ; Remove the start-with-Windows entry the app creates (tauri-plugin-autostart, app name "Macropad"), but not when
  ; this uninstall is part of an update, so updating keeps the user's choice.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Macropad"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "Macropad"
  ${EndIf}
!macroend
