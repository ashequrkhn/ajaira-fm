; Custom NSIS installer & uninstaller hooks for Ajaira FM
; Tracks whether WebView2 Runtime was installed by Ajaira FM (vs. pre-existing)
; and gives the user an explicit opt-in checkbox + warning before removing the shared runtime.

!include "nsDialogs.nsh"

Var UninstallWebView2Checkbox
Var UninstallWebView2CheckboxState
Var WebView2OptDialog
Var WebView2OptLabel

!macro NSIS_HOOK_PREFINISHPAGE
  UninstPage custom un.WebView2OptCreate un.WebView2OptLeave

  Function un.WebView2OptCreate
    ${If} $UpdateMode = 1
    ${OrIf} $PassiveMode = 1
    ${OrIf} ${Silent}
      Abort
    ${EndIf}

    ReadRegDWORD $0 HKCU "Software\Ajaira FM" "WebView2InstalledByUs"
    ${If} $0 <> 1
      Abort
    ${EndIf}

    StrCpy $UninstallWebView2CheckboxState 0
    !insertmacro MUI_HEADER_TEXT "Optional Dependency Cleanup" "Microsoft Edge WebView2 Runtime was installed with Ajaira FM."
    nsDialogs::Create 1018
    Pop $WebView2OptDialog
    ${If} $WebView2OptDialog == error
      Abort
    ${EndIf}

    ${NSD_CreateCheckbox} 0 12u 100% 14u "Also uninstall Microsoft Edge WebView2 Runtime"
    Pop $UninstallWebView2Checkbox

    ${NSD_CreateLabel} 14u 32u 92% 48u "Warning: Evergreen WebView2 Runtime is a shared Windows dependency. Other applications installed after Ajaira FM may stop working if you remove it."
    Pop $WebView2OptLabel

    nsDialogs::Show
  FunctionEnd

  Function un.WebView2OptLeave
    ${NSD_GetState} $UninstallWebView2Checkbox $UninstallWebView2CheckboxState
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Record whether WebView2 Runtime was installed by this installer.
  ; In webview2.nsh, $Webview2Version is "" only if WebView2 was NOT present beforehand,
  ; and $Webview2InstallExitCode is "0" if Section WebView2 ran and succeeded.
  ${If} $UpdateMode <> 1
    ${If} $Webview2Version == ""
    ${AndIf} $Webview2InstallExitCode == "0"
      WriteRegDWORD HKCU "Software\Ajaira FM" "WebView2InstalledByUs" 1
    ${Else}
      ReadRegDWORD $0 HKCU "Software\Ajaira FM" "WebView2InstalledByUs"
      ${If} $0 == ""
        WriteRegDWORD HKCU "Software\Ajaira FM" "WebView2InstalledByUs" 0
      ${EndIf}
    ${EndIf}
  ${EndIf}

  ; Add a Start Menu shortcut for the uninstaller alongside the app shortcut
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    CreateShortCut "$SMPROGRAMS\$StartMenuFolder\Uninstall ${PRODUCTNAME}.lnk" "$INSTDIR\uninstall.exe"
  !insertmacro MUI_STARTMENU_WRITE_END
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ; Remove Start Menu uninstaller shortcut if present
    !insertmacro MUI_STARTMENU_GETFOLDER Application $0
    Delete "$SMPROGRAMS\$0\Uninstall ${PRODUCTNAME}.lnk"
    RMDir "$SMPROGRAMS\$0"

    ; Honor the uninstaller's "Delete app data" checkbox before removing user clips/config/cache
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      RMDir /r "$APPDATA\Ajaira FM"
      RMDir /r "$LOCALAPPDATA\Ajaira FM"
      RMDir /r "$APPDATA\${BUNDLEID}"
      RMDir /r "$LOCALAPPDATA\${BUNDLEID}"
    ${EndIf}

    ; Only uninstall WebView2 Runtime if this installer installed it AND the user explicitly opted in
    ReadRegDWORD $0 HKCU "Software\Ajaira FM" "WebView2InstalledByUs"
    ${If} $0 = 1
    ${AndIf} $UninstallWebView2CheckboxState = ${BST_CHECKED}
      StrCpy $1 ""
      ${If} ${RunningX64}
        ReadRegStr $1 HKLM "SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView" "UninstallString"
      ${Else}
        ReadRegStr $1 HKLM "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView" "UninstallString"
      ${EndIf}
      ${If} $1 == ""
        ReadRegStr $1 HKCU "SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft EdgeWebView" "UninstallString"
      ${EndIf}
      ${If} $1 != ""
        DetailPrint "Removing WebView2 Runtime (installed by Ajaira FM)..."
        ExecWait '$1 --force-uninstall'
      ${EndIf}
    ${EndIf}

    DeleteRegKey HKCU "Software\Ajaira FM"
  ${EndIf}
!macroend
