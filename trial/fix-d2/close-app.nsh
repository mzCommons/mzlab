; The step of the Tauri installer that closes a running mzLab, written again (included by NSIS_HOOK_PREINSTALL, after the template's own macro and before
; its first use). The template asks Windows who has mzlab.exe open and closes every answer by force, also a program that is only reading the file. Here only
; mzLab is closed; the others get time to finish, and if they do not the installer gives up before it changes anything. Issue 9153; for the services of
; Windows that check a new program see tauri-apps/tauri 16809. Check: `busy` and `holder` in crates/mzlab-desktop/tests/installer_check.py.

!macroundef CheckIfAppIsRunning

!define MZLAB_MOST 64            ; processes read in one answer
!define MZLAB_INFO 668           ; bytes of a RM_PROCESS_INFO: process id and start time (12), names, kind, status, session, restart
!define MZLAB_TICK 250           ; ms between two looks
!ifndef MZLAB_CLOSES             ; ticks before mzLab is closed without a question: after an update was asked for, it is closing by itself
  !define MZLAB_CLOSES 12
!endif
!define MZLAB_TRIES 8            ; times that closing it may fail
!define MZLAB_READS 40           ; ticks for a program that only reads the file: it can be written, but not always replaced
!define MZLAB_LOCKS 240          ; ticks for one that locks it

; $MzlabHeld: how many have the file open. $MzlabOwn: how many of them are mzLab, listed in $MzlabOwnList. $MzlabLocked: 1 when the file cannot be written.
!macro MZLAB_WHO executablePath
  StrCpy $MzlabHeld 0
  StrCpy $MzlabOwn 0
  !insertmacro RestartManager_StartSession $RestartManagerSession
  ${If} $RestartManagerSession != ""
    !insertmacro RestartManager_RegisterFile $RestartManagerSession "${executablePath}"
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmGetList(i $RestartManagerSession, *i .r1, *i ${MZLAB_MOST} r2, p $MzlabList, *i .r3) i .r0'
      ${If} $0 = 234          ; ERROR_MORE_DATA: more than fit, none of them read
        StrCpy $MzlabHeld $1
        StrCpy $2 0
      ${ElseIf} $0 = 0
        StrCpy $MzlabHeld $2
      ${Else}
        StrCpy $2 0
      ${EndIf}
      StrCpy $4 0
      ${DoWhile} $4 < $2
        IntOp $5 $4 * ${MZLAB_INFO}
        IntPtrOp $5 $MzlabList + $5
        System::Call '*$5(i .r6, i .r7, i .r8)'
        StrCpy $9 ""
        System::Call 'kernel32::OpenProcess(i 0x1000, i 0, i r6) p .r1'      ; PROCESS_QUERY_LIMITED_INFORMATION
        ${If} $1 P<> 0
          System::Call 'kernel32::QueryFullProcessImageNameW(p r1, i 0, w .r9, *i ${NSIS_MAX_STRLEN})'
          System::Call 'kernel32::CloseHandle(p r1)'
        ${EndIf}
        IntPtrOp $1 $5 + 12
        System::Call '*$1(&w256 .r3)'
        IntPtrOp $1 $5 + 524
        System::Call '*$1(&w64 .r1)'
        FileOpen $0 "C:\watch\who.txt" a
        FileSeek $0 0 END
        FileWrite $0 "look $MzlabTicks: pid $6 [$3] service [$1] image [$9]$\r$\n"
        FileClose $0
        StrLen $3 "\${MAINBINARYNAME}.exe"
        StrCpy $9 $9 "" -$3
        ${If} $9 == "\${MAINBINARYNAME}.exe"
          IntOp $5 $MzlabOwn * 12
          IntPtrOp $5 $MzlabOwnList + $5
          System::Call '*$5(i r6, i r7, i r8)'
          IntOp $MzlabOwn $MzlabOwn + 1
        ${EndIf}
        IntOp $4 $4 + 1
      ${Loop}
    ${EndIf}
    !insertmacro RestartManager_EndSession $RestartManagerSession
  ${EndIf}

  StrCpy $MzlabLocked 0
  !ifdef __UNINSTALL__      ; asks for what the next command needs: to delete the file here, to write it in the installer
    System::Call 'kernel32::CreateFileW(w "${executablePath}", i 0x00010000, i 7, p 0, i 3, i 0, p 0) p .r0 ? e'
  !else
    System::Call 'kernel32::CreateFileW(w "${executablePath}", i 0x40000000, i 1, p 0, i 3, i 0, p 0) p .r0 ? e'
  !endif
  Pop $1
  ${If} $0 P<> -1
    System::Call 'kernel32::CloseHandle(p r0)'
  ${ElseIf} $1 = 32         ; ERROR_SHARING_VIOLATION; any other error is for the command itself to tell
    StrCpy $MzlabLocked 1
  ${EndIf}
!macroend

; Closes mzLab and nothing else, the way Windows closes a program before an update: it is asked first and ended only if it does not answer. $0: 0 when done.
!macro MZLAB_CLOSE_OWN
  StrCpy $0 1
  !insertmacro RestartManager_StartSession $RestartManagerSession
  ${If} $RestartManagerSession != ""
    System::Call 'RSTRTMGR::RmRegisterResources(i $RestartManagerSession, i 0, p 0, i $MzlabOwn, p $MzlabOwnList, i 0, p 0) i .r0'
    ${If} $0 = 0
      System::Call 'RSTRTMGR::RmShutdown(i $RestartManagerSession, i ${RmForceShutdown}, p 0) i .r0'
    ${EndIf}
    !insertmacro RestartManager_EndSession $RestartManagerSession
  ${EndIf}
!macroend

!macro CheckIfAppIsRunning executablePath productName
  !define UniqueID ${__LINE__}
  nsis_tauri_utils::StrReplace "$(appRunning)" "{{product_name}}" "${productName}"
  Pop $AppRunningMessage
  nsis_tauri_utils::StrReplace "$(appRunningOkKill)" "{{product_name}}" "${productName}"
  Pop $AppRunningPrompt
  nsis_tauri_utils::StrReplace "$(failedToKillApp)" "{{product_name}}" "${productName}"
  Pop $FailedToKillAppMessage
  System::Store S
  System::Alloc 42752       ; MZLAB_MOST * MZLAB_INFO
  Pop $MzlabList
  System::Alloc 768         ; MZLAB_MOST * 12
  Pop $MzlabOwnList
  StrCpy $MzlabTicks 0
  StrCpy $MzlabAsked 0
  StrCpy $MzlabStop ""

  ${Do}
    !insertmacro MZLAB_WHO "${executablePath}"
    ${If} $MzlabHeld = 0
    ${AndIf} $MzlabLocked = 0
      ${ExitDo}
    ${EndIf}

    ${If} $MzlabOwn > 0
      ${If} ${Silent}
      ${OrIf} $PassiveMode = 1
        ${If} $MzlabTicks >= ${MZLAB_CLOSES}
        ${AndIf} $MzlabAsked = 0
          StrCpy $MzlabAsked 1
        ${EndIf}
      ${ElseIf} $MzlabAsked = 0
        MessageBox MB_OKCANCEL $AppRunningPrompt IDOK agreed_${UniqueID}
        StrCpy $MzlabStop $AppRunningMessage
        StrCpy $MzlabAsked -1      ; the user said no: nothing more to tell
        ${ExitDo}
        agreed_${UniqueID}:
        StrCpy $MzlabAsked 1
      ${EndIf}
      ${If} $MzlabAsked >= ${MZLAB_TRIES}
        StrCpy $MzlabStop $FailedToKillAppMessage
        ${ExitDo}
      ${ElseIf} $MzlabAsked > 0
        !insertmacro MZLAB_CLOSE_OWN
        ${IfThen} $0 <> 0 ${|} IntOp $MzlabAsked $MzlabAsked + 1 ${|}      ; one that ended meanwhile is an error too: the next look tells
      ${EndIf}
    ${ElseIf} $MzlabLocked = 0
      ${IfThen} $MzlabTicks >= ${MZLAB_READS} ${|} ${ExitDo} ${|}
    ${EndIf}

    ${If} $MzlabTicks >= ${MZLAB_LOCKS}
      StrCpy $MzlabStop "${productName} was not changed: Windows or another program is still using ${executablePath}.$\n$\nTry again in a minute. If it happens again, restart the computer."
      ${ExitDo}
    ${EndIf}
    ${If} $MzlabTicks = 4
      DetailPrint "Waiting until nobody uses the file of ${productName}"
    ${EndIf}
    Sleep ${MZLAB_TICK}
    IntOp $MzlabTicks $MzlabTicks + 1
  ${Loop}

  System::Free $MzlabList
  System::Free $MzlabOwnList
  System::Store L
  ${If} $MzlabStop != ""
    ${If} ${Silent}
      !insertmacro WriteErrorToConsole "$MzlabStop$\n"
    ${EndIf}
    !ifndef __UNINSTALL__
      ; an update asked for in the app, which closed for it (/R: start it again at the end): the old version comes back, before the message, which can wait for hours
      ${GetParameters} $R8
      ClearErrors
      ${GetOptions} $R8 "/R" $R9
      ${IfNot} ${Errors}
      ${AndIf} $MzlabOwn = 0
        FileOpen $R9 "C:\watch\who.txt" a
        FileSeek $R9 0 END
        FileWrite $R9 "MARK before RunAsUser$\r$\n"
        FileClose $R9
        nsis_tauri_utils::RunAsUser "${executablePath}" ""
        StrCpy $R9 0
        ${Do}
          System::Call 'user32::FindWindowW(w "Tauri Window", p 0) p .R8'
          ${If} $R8 <> 0
            System::Call 'user32::IsWindowVisible(p R8) i .R8'
          ${EndIf}
          ${If} $R8 <> 0
          ${OrIf} $R9 >= 80
            ${ExitDo}
          ${EndIf}
          Sleep 250
          IntOp $R9 $R9 + 1
        ${Loop}
        Sleep 1000
        FileOpen $R9 "C:\watch\who.txt" a
        FileSeek $R9 0 END
        FileWrite $R9 "MARK after RunAsUser$\r$\n"
        FileClose $R9
      ${EndIf}
    !endif
    ${IfNot} ${Silent}
    ${AndIf} $MzlabAsked <> -1
        FileOpen $R9 "C:\watch\who.txt" a
        FileSeek $R9 0 END
        FileWrite $R9 "MARK before MessageBox$\r$\n"
        FileClose $R9
      System::Call 'user32::SetWindowPos(p $HWNDPARENT, p -1, i 0, i 0, i 0, i 0, i 0x13) i .r9'
      MessageBox MB_OK|MB_ICONEXCLAMATION|MB_TOPMOST $MzlabStop
    ${EndIf}
    Abort $MzlabStop
  ${EndIf}
  !undef UniqueID
!macroend
