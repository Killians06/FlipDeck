; FlipDeck : étapes ajoutées à l'installeur NSIS généré par Tauri.
; Après l'installation de FlipDeck, on vérifie que le driver Logitech du Flight Instrument Panel
; (DirectOutput) est présent. S'il manque, on propose de le télécharger chez Logitech et de l'installer.

!define FLIPDECK_FIP_URL "https://download01.logi.com/web/ftp/pub/techsupport/simulation/Flight_Instrument_Panel_x64_Drivers_8.0.134.0.exe"
!define FLIPDECK_FIP_PAGE "https://support.logi.com/hc/en-us/articles/360024848713"
!define FLIPDECK_FIP_FILE "Flight_Instrument_Panel_x64_Drivers_8.0.134.0.exe"

; Laisse "1" sur la pile si DirectOutput.dll est installé, "0" sinon.
Function FlipDeckFipDriverPresent
  Push $0
  SetRegView 64
  ReadRegStr $0 HKLM "SOFTWARE\Logitech\DirectOutput" "DirectOutput"
  StrCmp $0 "" 0 +2
    ReadRegStr $0 HKLM "SOFTWARE\Saitek\DirectOutput" "DirectOutput"
  SetRegView lastused
  StrCmp $0 "" fallback
  IfFileExists "$0" present
  fallback:
  IfFileExists "$PROGRAMFILES64\Logitech\DirectOutput\DirectOutput.dll" present
  StrCpy $0 "0"
  Goto end
  present:
  StrCpy $0 "1"
  end:
  Exch $0
FunctionEnd

Function FlipDeckCheckFipDriver
  Push $R0
  Push $R1
  Push $R2

  Call FlipDeckFipDriverPresent
  Pop $R0
  StrCmp $R0 "1" 0 +3
    DetailPrint "Driver Logitech Flight Instrument Panel : présent"
    Goto done
  ; Installation silencieuse (/S) : on ne pose pas de question.
  IfSilent done

  MessageBox MB_YESNO|MB_ICONQUESTION "Le driver Logitech « Flight Instrument Panel » n'est pas installé sur cet ordinateur.$\r$\n$\r$\nFlipDeck en a besoin pour afficher tes pages sur le FIP.$\r$\n$\r$\nLe télécharger chez Logitech (3 Mo) et l'installer maintenant ?" IDYES install
  MessageBox MB_OK|MB_ICONINFORMATION "D'accord. Tu pourras l'installer plus tard : FlipDeck propose le lien dans ses Réglages."
  Goto done

  install:
  StrCpy $R1 "$TEMP\${FLIPDECK_FIP_FILE}"
  Delete "$R1"
  DetailPrint "Téléchargement du driver Logitech…"
  nsExec::ExecToLog `powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$ProgressPreference = 'SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; Invoke-WebRequest -UseBasicParsing -Uri '${FLIPDECK_FIP_URL}' -OutFile '$R1'"`
  Pop $R2
  IfFileExists "$R1" 0 download_failed

  DetailPrint "Installation du driver Logitech (suis les étapes de son installeur)…"
  ; ExecShellWait déclenche la demande d'élévation (UAC) qu'exige l'installeur Logitech.
  ExecShellWait "open" "$R1"
  Delete "$R1"

  Call FlipDeckFipDriverPresent
  Pop $R0
  StrCmp $R0 "1" 0 not_detected
    DetailPrint "Driver Logitech installé"
    MessageBox MB_OK|MB_ICONINFORMATION "Le driver est installé. Si ton FIP était déjà branché, débranche-le puis rebranche-le."
    Goto done
  not_detected:
    MessageBox MB_OK|MB_ICONEXCLAMATION "Le driver ne semble pas installé (installation annulée ?).$\r$\nTu pourras l'installer plus tard depuis les Réglages de FlipDeck."
    Goto done

  download_failed:
  DetailPrint "Téléchargement impossible (code $R2)"
  MessageBox MB_YESNO|MB_ICONEXCLAMATION "Impossible de télécharger le driver.$\r$\n$\r$\nOuvrir la page Logitech pour le télécharger toi-même ?" IDNO done
  ExecShell "open" "${FLIPDECK_FIP_PAGE}"

  done:
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

!macro NSIS_HOOK_POSTINSTALL
  Call FlipDeckCheckFipDriver
!macroend
