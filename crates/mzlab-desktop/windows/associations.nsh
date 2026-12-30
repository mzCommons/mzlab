; Hooks of the Tauri installer (bundle.windows.nsis.installerHooks): mzLab never takes a file type from the program that already opens it.
; The template makes every type of bundle.fileAssociations ours for the user, backs up only the user's own choice (not the one of the whole
; machine) and at an update backs up itself. Here a type with an owner goes back to the owner, mzLab stays in its "Open with" list, and the
; uninstall leaves no empty or dead entry. Types and classes as in tauri.conf.json (tests/test_nsis_associations.py). Check: crates/mzlab-desktop/tests/installer_check.py.

; The template has no key for it: a window larger than the program, not the 8 MB of NSIS (installer 2 % smaller). The compressor is set above the hooks.
SetCompressorDictSize 64

!macro MZLAB_EACH DO
  !insertmacro ${DO} "mzML" "mzML"
  !insertmacro ${DO} "mzXML" "mzXML"
  !insertmacro ${DO} "mzdata" "mzData"
  !insertmacro ${DO} "mzMLb" "mzMLb"
  !insertmacro ${DO} "mz5" "mz5"
  !insertmacro ${DO} "imzML" "imzML"
  !insertmacro ${DO} "mzpeak" "mzPeak"
  !insertmacro ${DO} "uimf" "UIMF"
  !insertmacro ${DO} "mbi" "MBI"
  !insertmacro ${DO} "iarc" "IARC"
  !insertmacro ${DO} "icp" "icp"
  !insertmacro ${DO} "jpf" "JPF"
  !insertmacro ${DO} "gaml" "GAML"
  !insertmacro ${DO} "animl" "AnIML"
  !insertmacro ${DO} "mzdb" "mzDB"
  !insertmacro ${DO} "mea" "MEA"
  !insertmacro ${DO} "t2d" "T2D"
  !insertmacro ${DO} "peg" "PEG"
  !insertmacro ${DO} "smp" "SMP"
  !insertmacro ${DO} "uep" "UEP"
  !insertmacro ${DO} "xms" "XMS"
  !insertmacro ${DO} "sms" "SMS"
  !insertmacro ${DO} "itm" "itm"
  !insertmacro ${DO} "ita" "ita"
  !insertmacro ${DO} "itmx" "itmx"
  !insertmacro ${DO} "itax" "itax"
  !insertmacro ${DO} "epos" "epos"
  !insertmacro ${DO} "rhit" "rhit"
  !insertmacro ${DO} "mcd" "mcd"
  !insertmacro ${DO} "ffc" "ffc"
  !insertmacro ${DO} "qmp" "qmp"
  !insertmacro ${DO} "sac" "sac"
  !insertmacro ${DO} "datx" "datx"
  !insertmacro ${DO} "raw" "raw"
  !insertmacro ${DO} "meth" "meth"
  !insertmacro ${DO} "wiff" "wiff"
  !insertmacro ${DO} "lcd" "lcd"
  !insertmacro ${DO} "qgd" "qgd"
  !insertmacro ${DO} "gcd" "gcd"
  !insertmacro ${DO} "u2" "u2"
  !insertmacro ${DO} "cmbx" "cmbx"
  !insertmacro ${DO} "cdf" "cdf"
  !insertmacro ${DO} "ket" "ket"
  !insertmacro ${DO} "scan" "wiff.scan"
!macroend

; An update: the type is ours, so the backup of the first install is put back before the template overwrites it with our own name.
!macro MZLAB_BEFORE EXT CLASS
  ReadRegStr $R8 SHCTX "Software\Classes\.${EXT}" ""
  ${If} $R8 == "${CLASS}"
    ReadRegStr $R9 SHCTX "Software\Classes\.${EXT}" "${CLASS}_backup"
    ${If} $R9 == ""
    ${OrIf} $R9 == "${CLASS}"
      DeleteRegValue SHCTX "Software\Classes\.${EXT}" ""
    ${Else}
      WriteRegStr SHCTX "Software\Classes\.${EXT}" "" "$R9"
    ${EndIf}
  ${EndIf}
!macroend

; The choice made in the app (src/assoc_win.rs) counts more than the owner: 1 stays ours, 0 goes back to nobody when no program had it.
!macro MZLAB_AFTER EXT CLASS
  ReadRegStr $R7 SHCTX "Software\Classes\.${EXT}" "mzLab_choice"
  ${If} $R7 == "0"
    DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${CLASS}"      ; alone in that list it would open the type again
  ${Else}
    WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${CLASS}" ""
  ${EndIf}
  ReadRegStr $R8 SHCTX "Software\Classes\.${EXT}" "${CLASS}_backup"
  ReadRegStr $R9 HKLM "Software\Classes\.${EXT}" ""
  ${If} $R7 == "1"
  ${ElseIf} $R8 != ""
    WriteRegStr SHCTX "Software\Classes\.${EXT}" "" "$R8"
  ${ElseIf} $R7 == "0"
    DeleteRegValue SHCTX "Software\Classes\.${EXT}" ""
  ${ElseIf} $R9 != ""
  ${AndIf} $R9 != "${CLASS}"
    DeleteRegValue SHCTX "Software\Classes\.${EXT}" ""
  ${EndIf}
!macroend

; The template restores the backup: when another program took the type meanwhile, that one is what must stay.
!macro MZLAB_BEFORE_REMOVE EXT CLASS
  ReadRegStr $R8 SHCTX "Software\Classes\.${EXT}" ""
  ${If} $R8 != "${CLASS}"
    WriteRegStr SHCTX "Software\Classes\.${EXT}" "${CLASS}_backup" "$R8"
  ${EndIf}
!macroend

!macro MZLAB_AFTER_REMOVE EXT CLASS
  ReadRegStr $R8 SHCTX "Software\Classes\.${EXT}" ""
  ${If} $R8 == ""
  ${OrIf} $R8 == "${CLASS}"
    DeleteRegValue SHCTX "Software\Classes\.${EXT}" ""      ; an empty value would hide the program of the whole machine
  ${EndIf}
  DeleteRegValue SHCTX "Software\Classes\.${EXT}" "${CLASS}_backup"
  DeleteRegValue SHCTX "Software\Classes\.${EXT}" "mzLab_choice"
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${CLASS}"
  DeleteRegKey /ifnosubkeys /ifnovalues SHCTX "Software\Classes\.${EXT}\OpenWithProgids"
  DeleteRegKey /ifnosubkeys /ifnovalues SHCTX "Software\Classes\.${EXT}"
!macroend

; SHChangeNotify(SHCNE_ASSOCCHANGED): the file manager reads the types again
!macro MZLAB_TELL_SHELL
  System::Call "shell32::SHChangeNotify(i 0x08000000, i 0x1000, p 0, p 0)"
!macroend

; The step that closes mzLab, ours in place of the template's. It comes first: when it gives up, the installed version keeps its file types too
Var MzlabList
Var MzlabOwnList
Var MzlabHeld
Var MzlabOwn
Var MzlabLocked
Var MzlabTicks
Var MzlabAsked
Var MzlabStop

!macro NSIS_HOOK_PREINSTALL
  !include "${TAURIDIR}\windows\close-app.nsh"
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro MZLAB_EACH MZLAB_BEFORE
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro MZLAB_EACH MZLAB_AFTER
  !insertmacro MZLAB_TELL_SHELL
  ; The template leaves out the command that removes the app without questions: winget and the tools of a company opened the window of the uninstaller
  ; and said "removed". Its publisher is the second word of the identifier ("github"); set here and not in tauri.conf.json, where it would also move the
  ; key that remembers the install folder
  WriteRegStr SHCTX "${UNINSTKEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "mzCommons"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  !insertmacro MZLAB_EACH MZLAB_BEFORE_REMOVE
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro MZLAB_EACH MZLAB_AFTER_REMOVE
  DeleteRegValue HKCU "Software\RegisteredApplications" "mzLab"      ; the page of mzLab in the default apps of Windows, written by the app
  DeleteRegKey HKCU "Software\mzLab\Capabilities"
  DeleteRegKey /ifempty HKCU "Software\mzLab"
  !insertmacro MZLAB_TELL_SHELL
!macroend
