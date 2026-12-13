!macro NSIS_HOOK_PREINSTALL
  Push $0
  Push $1
  SetRegView 64
  ReadRegDWORD $0 HKLM "SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64" "Installed"
  ${If} $0 != 1
    DetailPrint "Memasang Microsoft Visual C++ Runtime (x64) ..."
    Delete "$TEMP\wemeet-vc_redist.x64.exe"
    NSISdl::download "https://aka.ms/vs/17/release/vc_redist.x64.exe" "$TEMP\wemeet-vc_redist.x64.exe"
    Pop $1
    ${If} $1 == "success"
      ExecShellWait "open" "$TEMP\wemeet-vc_redist.x64.exe" "/install /quiet /norestart" SW_HIDE
      Delete "$TEMP\wemeet-vc_redist.x64.exe"
    ${Else}
      MessageBox MB_OK|MB_ICONEXCLAMATION "Microsoft Visual C++ Runtime tidak bisa diunduh. wemeet.bot tetap dipasang, tetapi baru bisa dibuka setelah paket itu dipasang dari https://aka.ms/vs/17/release/vc_redist.x64.exe" /SD IDOK
    ${EndIf}
  ${EndIf}
  Pop $1
  Pop $0
!macroend
