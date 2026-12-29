; Passos do instalador além dos do Tauri. Rodam como administrador.

!macro NSIS_HOOK_PREINSTALL
  ; O serviço segura o próprio executável.
  ${If} ${FileExists} "$INSTDIR\akko-ajudante.exe"
    ExecWait '"$INSTDIR\akko-ajudante.exe" parar-servico'
  ${EndIf}
  RMDir /r "$INSTDIR\interface"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\akko-ajudante.exe" instalar-servico'

  ; Até a 0.7 o app ficava na pasta da pessoa. Apaga só o que aquele instalador pôs lá: a
  ; desinstalação de lá não é executada, porque qualquer programa poderia tê-la trocado.
  SetShellVarContext current
  ReadRegStr $R0 HKCU "${UNINSTKEY}" "InstallLocation"
  StrCpy $R1 0
  StrCpy $R2 0
  ${If} $R0 == '"$LOCALAPPDATA\${PRODUCTNAME}"'
    StrCpy $R1 1
    ${If} ${FileExists} "$DESKTOP\${PRODUCTNAME}.lnk"
      StrCpy $R2 1
    ${EndIf}
    Delete "$LOCALAPPDATA\${PRODUCTNAME}\akko-native.exe"
    Delete "$LOCALAPPDATA\${PRODUCTNAME}\uninstall.exe"
    RMDir "$LOCALAPPDATA\${PRODUCTNAME}"
    Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    Delete "$DESKTOP\${PRODUCTNAME}.lnk"
    DeleteRegKey HKCU "${UNINSTKEY}"
  ${EndIf}
  SetShellVarContext all
  ; Numa atualização o instalador não cria atalhos, e os antigos acabaram de sair.
  ${If} $R1 = 1
    CreateShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$SMPROGRAMS\${PRODUCTNAME}.lnk"
  ${EndIf}
  ${If} $R2 = 1
    CreateShortcut "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "$DESKTOP\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\akko-ajudante.exe" remover-servico'
  ; Uma atualização por arquivos pode ter trazido alguns que este desinstalador não conhece.
  RMDir /r "$INSTDIR\interface"
  Delete "$INSTDIR\historico-ajudante.txt"
  Delete "$INSTDIR\*.velho"
!macroend
