; BootTime custom Fluent NSIS installer / updater / uninstaller pages (#11).
; Adapted from the Argus Windows installer UI architecture (Win32 + GDI+ + nsDialogs).
;
; Sizes are logical pixels at 96 DPI; BtScale converts them for the active monitor DPI
; (the installer manifest enables PerMonitorV2 DPI awareness).
; Registers: macros use $R0-$R9 as scratch; page functions use $0-$7.

!include nsDialogs.nsh

; Window styles combined as constants because System::Call cannot OR expressions inline.
!define BT_TEXT 0x50000181   ; WS_CHILD | WS_VISIBLE | SS_CENTER | SS_NOTIFY | SS_NOPREFIX
!define BT_LABEL 0x50000180  ; WS_CHILD | WS_VISIBLE | SS_NOTIFY | SS_NOPREFIX
!define BT_PATH 0x50008180   ; WS_CHILD | WS_VISIBLE | SS_NOTIFY | SS_NOPREFIX | SS_PATHELLIPSIS
!define BT_BUTTON 0x50018080 ; WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_BITMAP | BS_FLAT
!define BT_ICON 0x50000043   ; WS_CHILD | WS_VISIBLE | SS_ICON | SS_REALSIZECONTROL
!define BT_CHECK 0x50010003  ; WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX
!define /ifndef SS_CENTER 0x1
!define /ifndef SS_PATHELLIPSIS 0x8000
!define /ifndef STM_SETICON 0x170
!define /ifndef PBM_SETBARCOLOR 0x409
!define /ifndef PBM_SETBKCOLOR 0x2001
!define /ifndef PBS_SMOOTH 0x1
!define /ifndef GWL_STYLE -16
!define /ifndef GWL_EXSTYLE -20

; ---- Theme (BootTime Fluent palette) ----
; SetCtlColors accepts compile-time hex literals only, so each role dispatches via macro.
!define BT_LIGHT_BG F3F3F3
!define BT_LIGHT_INK 1B1C22
!define BT_LIGHT_INK2 5B5F6D
!define BT_LIGHT_INK3 7A7E8C
!define BT_LIGHT_ACCENT 0067C0
!define BT_LIGHT_ON_ACCENT FFFFFF
!define BT_LIGHT_TRACK D5D9E2
!define BT_DARK_BG 202020
!define BT_DARK_INK F1F2F6
!define BT_DARK_INK2 A9ADBB
!define BT_DARK_INK3 7C8090
!define BT_DARK_ACCENT 4CC2FF
!define BT_DARK_ON_ACCENT 00213B
!define BT_DARK_TRACK 35353A

!macro BtPaint HWND ROLE
  ${If} $BtDark = 1
    !insertmacro BtPaint_${ROLE} ${HWND} DARK
  ${Else}
    !insertmacro BtPaint_${ROLE} ${HWND} LIGHT
  ${EndIf}
!macroend
!macro BtPaint_page HWND T
  SetCtlColors ${HWND} ${BT_${T}_INK} ${BT_${T}_BG}
!macroend
!macro BtPaint_ink HWND T
  SetCtlColors ${HWND} ${BT_${T}_INK} ${BT_${T}_BG}
!macroend
!macro BtPaint_ink2 HWND T
  SetCtlColors ${HWND} ${BT_${T}_INK2} ${BT_${T}_BG}
!macroend
!macro BtPaint_ink3 HWND T
  SetCtlColors ${HWND} ${BT_${T}_INK3} ${BT_${T}_BG}
!macroend
!macro BtPaint_link HWND T
  SetCtlColors ${HWND} ${BT_${T}_ACCENT} ${BT_${T}_BG}
!macroend

Var BtDpi
Var BtWidth
Var BtHeight
Var BtInner
Var BtDark
Var BtClientWidth
Var BtClientHeight
Var BtBgRef
Var BtAccentRef
Var BtOnAccentRef
Var BtTrackRef
Var BtInk3Ref
Var BtHoverRef
Var BtPressedRef
Var BtFontHero
Var BtFontTitle
Var BtFontBody
Var BtFontSmall
Var BtFontButton
Var BtButtonBitmap
Var BtMainButton
Var BtButtonState

!macro BtScale VAR VALUE
  IntOp ${VAR} ${VALUE} * $BtDpi
  IntOp ${VAR} ${VAR} / 96
!macroend
!define BtScale "!insertmacro BtScale"

; Convert compile-time RRGGBB hex into Win32 COLORREF (0x00BBGGRR).
!macro BtColorRef VAR HEX
  IntOp $R8 0x${HEX} + 0
  IntOp $R9 $R8 & 0xFF
  IntOp $R9 $R9 << 16
  IntOp ${VAR} $R8 & 0xFF00
  IntOp ${VAR} ${VAR} | $R9
  IntOp $R8 $R8 >> 16
  IntOp ${VAR} ${VAR} | $R8
!macroend

!macro BtFont VAR PX WEIGHT
  ${BtScale} $R0 ${PX}
  IntOp $R0 0 - $R0
  System::Call 'gdi32::CreateFontW(i R0, i 0, i 0, i 0, i ${WEIGHT}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "$(BtFace)") p .s'
  Pop ${VAR}
!macroend

!macro BtCall NAME
  !ifdef __UNINSTALL__
    Call un.${NAME}
  !else
    Call ${NAME}
  !endif
!macroend

!macro BtOnClick HWND NAME
  !ifdef __UNINSTALL__
    ${NSD_OnClick} ${HWND} un.${NAME}
  !else
    ${NSD_OnClick} ${HWND} ${NAME}
  !endif
!macroend

; ---- Controls ----
!macro BtControl OUT PARENT CLASS STYLE EXSTYLE X Y W H TEXT FONT
  ${BtScale} $R1 ${X}
  ${BtScale} $R2 ${Y}
  ${BtScale} $R3 ${W}
  ${BtScale} $R4 ${H}
  !if "${PARENT}" == "dialog"
    nsDialogs::CreateControl ${CLASS} ${STYLE} ${EXSTYLE} $R1 $R2 $R3 $R4 "${TEXT}"
  !else
    System::Call 'user32::CreateWindowExW(i ${EXSTYLE}, w "${CLASS}", w "${TEXT}", i ${STYLE}, i R1, i R2, i R3, i R4, p ${PARENT}, p 0, p 0, p 0) p .s'
  !endif
  Pop ${OUT}
  !if "${FONT}" != "0"
    SendMessage ${OUT} ${WM_SETFONT} ${FONT} 1
  !endif
!macroend

!macro BtTextWidth OUT TEXT FONT
  System::Call 'user32::GetDC(p 0) p .R7'
  System::Call 'gdi32::SelectObject(p R7, p ${FONT}) p .R8'
  StrLen $R9 "${TEXT}"
  System::Call '*(i, i) p .R6'
  System::Call 'gdi32::GetTextExtentPoint32W(p R7, w "${TEXT}", i R9, p R6)'
  System::Call '*$R6(i .R9)'
  System::Free $R6
  System::Call 'gdi32::SelectObject(p R7, p R8)'
  System::Call 'user32::ReleaseDC(p 0, p R7)'
  IntOp ${OUT} $R9 * 96
  IntOp ${OUT} ${OUT} / $BtDpi
!macroend

!macro BtText OUT PARENT Y H TEXT FONT ROLE
  !insertmacro BtControl ${OUT} ${PARENT} STATIC ${BT_TEXT} 0 24 ${Y} $BtInner ${H} "${TEXT}" ${FONT}
  !insertmacro BtPaint ${OUT} ${ROLE}
!macroend

!macro BtLink OUT Y TEXT
  !insertmacro BtTextWidth $R5 "${TEXT}" $BtFontBody
  IntOp $R5 $R5 + 4
  IntOp $R0 $BtWidth - $R5
  IntOp $R0 $R0 / 2
  !insertmacro BtControl ${OUT} dialog LINK ${__NSD_Link_STYLE} 0 $R0 ${Y} $R5 22 "${TEXT}" $BtFontBody
  !insertmacro BtPaint ${OUT} link
!macroend

!macro BtButton OUT Y W TEXT ENABLED
  IntOp $R0 $BtWidth - ${W}
  IntOp $R0 $R0 / 2
  !insertmacro BtControl ${OUT} dialog BUTTON ${BT_BUTTON} 0 $R0 ${Y} ${W} 40 "${TEXT}" $BtFontButton
  EnableWindow ${OUT} ${ENABLED}
  StrCpy $BtMainButton ${OUT}
  StrCpy $BtButtonState -1
  Push ${OUT}
  Push "${TEXT}"
  Push ${ENABLED}
  !insertmacro BtCall BtDrawButton
  !ifdef __UNINSTALL__
    ${NSD_CreateTimer} un.BtButtonFeedback 50
  !else
    ${NSD_CreateTimer} BtButtonFeedback 50
  !endif
!macroend

; Centered checkbox with separate themed label so text color matches light/dark mode.
!macro BtCheck OUT Y TEXT CHECKED TOGGLE_FN
  !insertmacro BtTextWidth $R5 "${TEXT}" $BtFontBody
  IntOp $R0 $R5 + 24
  IntOp $R5 $R5 + 10
  IntOp $R0 $BtWidth - $R0
  IntOp $R0 $R0 / 2
  IntOp $R6 ${Y} + 2
  !insertmacro BtControl ${OUT} dialog BUTTON ${BT_CHECK} 0 $R0 $R6 16 18 "" 0
  !insertmacro BtPaint ${OUT} page
  ${If} $BtDark = 1
    System::Call 'uxtheme::SetWindowTheme(p ${OUT}, w "DarkMode_Explorer", p 0)'
  ${EndIf}
  ${If} ${CHECKED} = 1
    SendMessage ${OUT} ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
  IntOp $R0 $R0 + 24
  !insertmacro BtControl $R6 dialog STATIC ${BT_LABEL} 0 $R0 ${Y} $R5 22 "${TEXT}" $BtFontBody
  !insertmacro BtPaint $R6 ink2
  ${NSD_OnClick} $R6 ${TOGGLE_FN}
!macroend

!macro BtLogo OUT PARENT Y SIZE
  IntOp $R0 $BtWidth - ${SIZE}
  IntOp $R0 $R0 / 2
  !insertmacro BtControl ${OUT} ${PARENT} STATIC ${BT_ICON} 0 $R0 ${Y} ${SIZE} ${SIZE} "" 0
  !insertmacro BtPaint ${OUT} page
  ${BtScale} $R6 ${SIZE}
  System::Call 'kernel32::GetModuleHandleW(p 0) p .R5'
  System::Call 'user32::LoadImageW(p R5, i 103, i 1, i R6, i R6, i 0) p .R5'
  SendMessage ${OUT} ${STM_SETICON} $R5 0
!macroend

; ---- Shared Functions (Installer + Uninstaller) ----
!macro BtSharedFunctions UN

Function ${UN}BtLoadTheme
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
  Pop $BtDpi
  ${If} $BtDpi < 96
    StrCpy $BtDpi 96
  ${EndIf}

  ClearErrors
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme"
  ${If} ${Errors}
    StrCpy $0 1
  ${EndIf}
  ${If} $0 = 0
    StrCpy $BtDark 1
    !insertmacro BtColorRef $BtBgRef ${BT_DARK_BG}
    !insertmacro BtColorRef $BtAccentRef ${BT_DARK_ACCENT}
    !insertmacro BtColorRef $BtOnAccentRef ${BT_DARK_ON_ACCENT}
    !insertmacro BtColorRef $BtTrackRef ${BT_DARK_TRACK}
    !insertmacro BtColorRef $BtInk3Ref ${BT_DARK_INK3}
    !insertmacro BtColorRef $BtHoverRef 60CDFF
    !insertmacro BtColorRef $BtPressedRef 3BB0EC
  ${Else}
    StrCpy $BtDark 0
    !insertmacro BtColorRef $BtBgRef ${BT_LIGHT_BG}
    !insertmacro BtColorRef $BtAccentRef ${BT_LIGHT_ACCENT}
    !insertmacro BtColorRef $BtOnAccentRef ${BT_LIGHT_ON_ACCENT}
    !insertmacro BtColorRef $BtTrackRef ${BT_LIGHT_TRACK}
    !insertmacro BtColorRef $BtInk3Ref ${BT_LIGHT_INK3}
    !insertmacro BtColorRef $BtHoverRef 005A9E
    !insertmacro BtColorRef $BtPressedRef 004C87
  ${EndIf}

  System::Call '*(i 1, p 0, i 0, i 0) p .r1'
  System::Call 'gdiplus::GdiplusStartup(*p .r0, p r1, p 0)'
  System::Free $1

  !insertmacro BtFont $BtFontHero 30 600
  !insertmacro BtFont $BtFontTitle 24 600
  !insertmacro BtFont $BtFontBody 14 400
  !insertmacro BtFont $BtFontSmall 12 400
  !insertmacro BtFont $BtFontButton 14 600
FunctionEnd

Function ${UN}BtGuiInit
  Call ${UN}BtLoadTheme
  !insertmacro BtPaint $HWNDPARENT page

  ; Windows 11 immersive dark/light title bar & matching caption color.
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i $BtDark, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i $BtBgRef, i 4)'

  ; Hide stock MUI2 branding, header, and separator controls.
  ${ForEach} $1 1028 1039 + 1
    GetDlgItem $0 $HWNDPARENT $1
    ${If} $0 <> 0
      ShowWindow $0 ${SW_HIDE}
    ${EndIf}
  ${Next}
  GetDlgItem $0 $HWNDPARENT 1256
  ShowWindow $0 ${SW_HIDE}
  Call ${UN}BtHideButtons

  ; Lock a consistent 500x380 logical client area centered on screen across all locales.
  System::Call '*(i, i, i, i) p .r1'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i .r4, i .r5, i .r6, i .r7)'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i, i, i .r2, i .r3)'
  System::Free $1
  IntOp $6 $6 - $4
  IntOp $7 $7 - $5
  ${BtScale} $8 500
  ${BtScale} $9 380
  IntOp $0 $6 - $2
  IntOp $0 $0 + $8
  IntOp $1 $7 - $3
  IntOp $1 $1 + $9
  IntOp $2 $6 - $0
  IntOp $2 $2 / 2
  IntOp $4 $4 + $2
  IntOp $3 $7 - $1
  IntOp $3 $3 / 2
  IntOp $5 $5 + $3
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r4, i r5, i r0, i r1, i 0x14)'
  System::Call '*(i, i, i, i) p .r1'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i, i, i .r2, i .r3)'
  System::Free $1
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i r2, i r3, i 0x14)'
  StrCpy $BtClientWidth $2
  StrCpy $BtClientHeight $3
  IntOp $BtWidth $2 * 96
  IntOp $BtWidth $BtWidth / $BtDpi
  IntOp $BtHeight $3 * 96
  IntOp $BtHeight $BtHeight / $BtDpi
  IntOp $BtInner $BtWidth - 48
FunctionEnd

Function ${UN}BtHideButtons
  ${ForEach} $1 1 3 + 1
    GetDlgItem $0 $HWNDPARENT $1
    ShowWindow $0 ${SW_HIDE}
  ${Next}
FunctionEnd

Function ${UN}BtButtonFeedback
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  System::Call 'user32::IsWindowEnabled(p $BtMainButton) i .r0'
  ${If} $0 <> 0
    StrCpy $0 1
    SendMessage $BtMainButton ${BM_GETSTATE} 0 0 $1
    IntOp $2 $1 & 8
    ${If} $2 <> 0
      IntOp $0 $0 | 2
    ${EndIf}
    IntOp $2 $1 & 4
    ${If} $2 <> 0
      IntOp $0 $0 | 8
    ${EndIf}
    System::Call '*(i, i) p .r1'
    System::Call 'user32::GetCursorPos(p r1)'
    System::Call '*$1(l .r2)'
    System::Call 'user32::WindowFromPoint(l r2) p .r3'
    System::Free $1
    ${If} $3 = $BtMainButton
      IntOp $0 $0 | 4
    ${EndIf}
  ${EndIf}
  ${If} $0 <> $BtButtonState
    StrCpy $BtButtonState $0
    System::Call 'user32::GetWindowTextW(p $BtMainButton, w .r1, i ${NSIS_MAX_STRLEN})'
    Push $BtMainButton
    Push $1
    Push $0
    Call ${UN}BtDrawButton
  ${EndIf}
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function ${UN}BtReleaseButton
  ${NSD_KillTimer} ${UN}BtButtonFeedback
  System::Call 'gdi32::DeleteObject(p $BtButtonBitmap)'
  StrCpy $BtButtonBitmap 0
  StrCpy $BtMainButton 0
FunctionEnd

Function ${UN}BtDrawButton
  Pop $R9
  Pop $R8
  Pop $R7
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  Push $9
  IntOp $0 $R9 & 1
  ${If} $0 <> 0
    StrCpy $8 $BtAccentRef
    StrCpy $9 $BtOnAccentRef
    IntOp $0 $R9 & 4
    ${If} $0 <> 0
      StrCpy $8 $BtHoverRef
    ${EndIf}
    IntOp $0 $R9 & 8
    ${If} $0 <> 0
      StrCpy $8 $BtPressedRef
    ${EndIf}
  ${Else}
    StrCpy $8 $BtTrackRef
    StrCpy $9 $BtInk3Ref
  ${EndIf}

  System::Call '*(i, i, i, i) p .r6'
  System::Call 'user32::GetClientRect(p R7, p r6)'
  System::Call '*$6(i, i, i .r4, i .r5)'
  System::Call 'user32::GetDC(p 0) p .r0'
  System::Call 'gdi32::CreateCompatibleDC(p r0) p .r1'
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  IntOp $7 0 - $5
  System::Call '*(i 40, i r4, i r7, &i2 1, &i2 24, i 0, i 0, i 0, i 0, i 0, i 0, i 0) p .r0'
  System::Call 'gdi32::CreateDIBSection(p r1, p r0, i 0, *p .r7, p 0, i 0) p .r2'
  System::Free $0
  System::Call 'gdi32::SelectObject(p r1, p r2) p .r3'

  System::Call 'gdi32::CreateSolidBrush(i $BtBgRef) p .r0'
  System::Call 'user32::FillRect(p r1, p r6, p r0)'
  System::Call 'gdi32::DeleteObject(p r0)'

  IntOp $0 $8 & 0xFF
  IntOp $0 $0 << 16
  IntOp $7 $8 & 0xFF00
  IntOp $0 $0 | $7
  IntOp $7 $8 >> 16
  IntOp $7 $7 & 0xFF
  IntOp $0 $0 | $7
  IntOp $8 $0 | 0xFF000000
  System::Call 'gdiplus::GdipCreateFromHDC(p r1, *p .r0)'
  System::Call 'gdiplus::GdipSetSmoothingMode(p r0, i 4)'
  System::Call 'gdiplus::GdipCreateSolidFill(i r8, *p .r8)'
  ${BtScale} $R6 6
  IntOp $R3 $R6 * 2
  IntOp $R4 $4 - $R3
  IntOp $R5 $5 - $R3
  System::Call 'gdiplus::GdipFillRectangleI(p r0, p r8, i R6, i 0, i R4, i r5)'
  System::Call 'gdiplus::GdipFillRectangleI(p r0, p r8, i 0, i R6, i r4, i R5)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i 0, i 0, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i R4, i 0, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i 0, i R5, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i R4, i R5, i R3, i R3)'
  System::Call 'gdiplus::GdipDeleteBrush(p r8)'
  System::Call 'gdiplus::GdipDeleteGraphics(p r0)'

  System::Call 'gdi32::SelectObject(p r1, p $BtFontButton)'
  System::Call 'gdi32::SetBkMode(p r1, i 1)'
  System::Call 'gdi32::SetTextColor(p r1, i r9)'
  System::Call 'user32::DrawTextW(p r1, w R8, i -1, p r6, i 0x25)'

  IntOp $0 $R9 & 2
  ${If} $0 <> 0
    ${BtScale} $0 4
    IntOp $4 $4 - $0
    IntOp $5 $5 - $0
    System::Call '*$6(i r0, i r0, i r4, i r5)'
    System::Call 'user32::DrawFocusRect(p r1, p r6)'
  ${EndIf}

  System::Call 'gdi32::SelectObject(p r1, p r3)'
  System::Call 'gdi32::DeleteDC(p r1)'
  System::Free $6
  SendMessage $R7 ${BM_SETIMAGE} 0 $2 $0
  StrCpy $BtButtonBitmap $2
  ${If} $0 <> 0
    System::Call 'gdi32::DeleteObject(p r0)'
  ${EndIf}
  Pop $9
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function ${UN}BtNext
  Pop $0
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

Function ${UN}BtStyleProgress
  Pop $6
  Call ${UN}BtHideButtons
  FindWindow $5 "#32770" "" $HWNDPARENT
  !insertmacro BtPaint $5 page
  System::Call 'user32::SetWindowPos(p r5, p 0, i 0, i 0, i $BtClientWidth, i $BtClientHeight, i 0x16)'

  ; Hide raw log list (1016) and "Show details" button (1027).
  GetDlgItem $0 $5 1016
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $5 1027
  ShowWindow $0 ${SW_HIDE}

  !insertmacro BtLogo $1 $5 74 64
  !insertmacro BtText $1 $5 152 36 "$6" $BtFontTitle ink

  GetDlgItem $0 $5 1004
  System::Call 'uxtheme::SetWindowTheme(p r0, w "", w "")'
  System::Call 'user32::GetWindowLongW(p r0, i ${GWL_STYLE}) i .r1'
  IntOp $1 $1 | ${PBS_SMOOTH}
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_STYLE}, i r1)'
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_EXSTYLE}, i 0)'
  SendMessage $0 ${PBM_SETBARCOLOR} 0 $BtAccentRef
  SendMessage $0 ${PBM_SETBKCOLOR} 0 $BtTrackRef
  IntOp $1 $BtWidth * 15
  IntOp $1 $1 / 100
  IntOp $2 $BtWidth * 70
  IntOp $2 $2 / 100
  ${BtScale} $1 $1
  ${BtScale} $2 $2
  ${BtScale} $3 210
  ${BtScale} $4 4
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r3, i r2, i r4, i 0x34)'

  GetDlgItem $0 $5 1006
  SendMessage $0 ${WM_SETFONT} $BtFontSmall 1
  !insertmacro BtPaint $0 ink3
  System::Call 'user32::GetWindowLongW(p r0, i ${GWL_STYLE}) i .r1'
  IntOp $1 $1 & 0xFFFFFFE0
  IntOp $1 $1 | ${SS_CENTER}
  IntOp $1 $1 | ${SS_PATHELLIPSIS}
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_STYLE}, i r1)'
  ${BtScale} $1 24
  ${BtScale} $2 $BtInner
  ${BtScale} $3 226
  ${BtScale} $4 20
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r3, i r2, i r4, i 0x34)'
FunctionEnd

!macroend
!insertmacro BtSharedFunctions ""
!insertmacro BtSharedFunctions "un."

; ---- Installer Pages ----
Var BtOldVersion
Var BtCompare ; 2 = fresh install, 1 = upgrade, 0 = reinstall, -1 = downgrade
Var BtLocationText
Var BtDesktopBox
Var BtLaunchApp

Function BtDetect
  StrCpy $BtCompare 2
  ReadRegStr $BtOldVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
  ReadRegStr $0 SHCTX "${UNINSTKEY}" "UninstallString"
  ${If} $0 != ""
    ${If} $BtOldVersion == ""
      StrCpy $BtCompare 1
    ${Else}
      nsis_tauri_utils::SemverCompare "${VERSION}" $BtOldVersion
      Pop $BtCompare
    ${EndIf}
  ${EndIf}
FunctionEnd

Function BtPageMain
  Call BtDetect
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}

  nsDialogs::Create 1018
  Pop $0
  !insertmacro BtPaint $0 page

  !insertmacro BtLogo $1 dialog 40 64
  !insertmacro BtText $1 dialog 116 44 "${PRODUCTNAME}" $BtFontHero ink
  !insertmacro BtText $1 dialog 162 40 "$(BtTagline)" $BtFontBody ink2

  StrCpy $2 1
  ${If} $BtCompare = 1
    StrCpy $6 "$(BtUpgradeFrom)"
    StrCpy $7 "$(BtUpgrade)"
  ${ElseIf} $BtCompare = 0
    StrCpy $6 "$(BtSameVersion)"
    StrCpy $7 "$(BtReinstall)"
  ${ElseIf} $BtCompare = -1
    StrCpy $6 "$(BtNewerInstalled)"
    !if "${ALLOWDOWNGRADES}" == "false"
      StrCpy $7 "$(BtInstall)"
      StrCpy $2 0
    !else
      StrCpy $7 "$(BtDowngrade)"
    !endif
  ${Else}
    StrCpy $6 "$(BtVersion)"
    StrCpy $7 "$(BtInstall)"
  ${EndIf}
  !insertmacro BtText $1 dialog 208 28 "$6" $BtFontSmall ink3

  !insertmacro BtButton $1 250 184 "$7" $2
  ${If} $2 = 1
    ${NSD_OnClick} $1 BtNext
  ${EndIf}

  IntOp $2 $BtHeight - 40
  IntOp $3 $BtWidth - 120
  StrCpy $4 0
  ${If} "$(^RTL)" == "1"
    StrCpy $4 0x00002000
  ${EndIf}
  !insertmacro BtControl $BtLocationText dialog STATIC ${BT_PATH} $4 24 $2 $3 20 "$(BtLocation)" $BtFontSmall
  !insertmacro BtPaint $BtLocationText ink3
  ${If} $BtCompare = 2
    IntOp $3 $BtWidth - 88
    !insertmacro BtControl $1 dialog LINK ${__NSD_Link_STYLE} 0 $3 $2 64 20 "$(BtChange)" $BtFontSmall
    !insertmacro BtPaint $1 link
    ${NSD_OnClick} $1 BtChangeLocation
  ${EndIf}

  Call BtHideButtons
  nsDialogs::Show
  Call BtReleaseButton
FunctionEnd

Function BtPageMainLeave
  !if "${ALLOWDOWNGRADES}" == "false"
    ${IfThen} $BtCompare = -1 ${|} Abort ${|}
  !endif
FunctionEnd

Function BtChangeLocation
  Pop $0
  nsDialogs::SelectFolderDialog "$(BtChooseFolder)" $INSTDIR
  Pop $0
  ${If} $0 != error
  ${AndIf} $0 != ""
    StrCpy $1 $0 1 -1
    ${If} $1 == "\"
      StrCpy $0 $0 -1
    ${EndIf}
    StrLen $1 "${PRODUCTNAME}"
    IntOp $1 0 - $1
    StrCpy $2 $0 "" $1
    ${If} $2 != "${PRODUCTNAME}"
      StrCpy $0 "$0\${PRODUCTNAME}"
    ${EndIf}
    StrCpy $INSTDIR $0
    SendMessage $BtLocationText ${WM_SETTEXT} 0 "STR:$(BtLocation)"
  ${EndIf}
FunctionEnd

Function BtPageProgress
  ${If} $UpdateMode = 1
  ${OrIf} $BtCompare = 1
    Push "$(BtUpdating)"
  ${Else}
    Push "$(BtInstalling)"
  ${EndIf}
  Call BtStyleProgress
FunctionEnd

Function BtToggleDesktop
  Pop $0
  SendMessage $BtDesktopBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    SendMessage $BtDesktopBox ${BM_SETCHECK} ${BST_UNCHECKED} 0
  ${Else}
    SendMessage $BtDesktopBox ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
FunctionEnd

Function BtPageFinish
  ${IfThen} $PassiveMode = 1 ${|} Abort ${|}

  nsDialogs::Create 1018
  Pop $0
  !insertmacro BtPaint $0 page
  StrCpy $BtLaunchApp 1

  !insertmacro BtLogo $1 dialog 40 64
  !insertmacro BtText $1 dialog 116 36 "$(BtInstalled)" $BtFontTitle ink
  !insertmacro BtText $1 dialog 156 26 "$(BtInstalledText)" $BtFontBody ink2
  ${If} $UpdateMode = 1
  ${OrIf} $BtCompare <> 2
    StrCpy $2 0
  ${Else}
    StrCpy $2 1
  ${EndIf}
  !insertmacro BtCheck $BtDesktopBox 194 "$(BtDesktopShortcut)" $2 BtToggleDesktop
  !insertmacro BtButton $1 238 184 "$(BtLaunch)" 1
  ${NSD_OnClick} $1 BtNext
  !insertmacro BtLink $1 292 "$(BtClose)"
  ${NSD_OnClick} $1 BtCloseOnly

  Call BtHideButtons
  nsDialogs::Show
  Call BtReleaseButton
FunctionEnd

Function BtCloseOnly
  Pop $0
  StrCpy $BtLaunchApp 0
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

Function BtPageFinishLeave
  SendMessage $BtDesktopBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
  ${If} $BtLaunchApp = 1
    Call RunMainBinary
  ${EndIf}
FunctionEnd

; ---- Uninstaller Pages ----
Var BtDeleteDataBox
Var BtRestoreAclBox

Function un.BtToggleDeleteData
  Pop $0
  SendMessage $BtDeleteDataBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    SendMessage $BtDeleteDataBox ${BM_SETCHECK} ${BST_UNCHECKED} 0
  ${Else}
    SendMessage $BtDeleteDataBox ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
FunctionEnd

Function un.BtToggleRestoreAcl
  Pop $0
  SendMessage $BtRestoreAclBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    SendMessage $BtRestoreAclBox ${BM_SETCHECK} ${BST_UNCHECKED} 0
  ${Else}
    SendMessage $BtRestoreAclBox ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
FunctionEnd

Function un.BtPageConfirm
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}

  nsDialogs::Create 1018
  Pop $0
  !insertmacro BtPaint $0 page

  !insertmacro BtLogo $1 dialog 28 56
  !insertmacro BtText $1 dialog 94 34 "$(BtUninstallTitle)" $BtFontTitle ink
  !insertmacro BtText $1 dialog 130 24 "$(BtUninstallText)" $BtFontBody ink2
  !insertmacro BtCheck $BtDeleteDataBox 166 "$(BtDeleteData)" $DeleteAppDataCheckboxState un.BtToggleDeleteData
  !insertmacro BtCheck $BtRestoreAclBox 194 "$(BtRestoreAcl)" $RestoreAclCheckboxState un.BtToggleRestoreAcl
  !insertmacro BtText $1 dialog 226 22 "$(BtStartupSafetyNote)" $BtFontSmall ink3
  !insertmacro BtButton $1 258 184 "$(BtUninstall)" 1
  ${NSD_OnClick} $1 un.BtNext
  !insertmacro BtLink $1 312 "$(BtCancel)"
  ${NSD_OnClick} $1 un.BtQuit

  Call un.BtHideButtons
  nsDialogs::Show
  Call un.BtReleaseButton
FunctionEnd

Function un.BtPageConfirmLeave
  SendMessage $BtDeleteDataBox ${BM_GETCHECK} 0 0 $DeleteAppDataCheckboxState
  SendMessage $BtRestoreAclBox ${BM_GETCHECK} 0 0 $RestoreAclCheckboxState
  SetAutoClose true
FunctionEnd

Function un.BtQuit
  Pop $0
  Quit
FunctionEnd

Function un.BtPageProgress
  Push "$(BtUninstalling)"
  Call un.BtStyleProgress
FunctionEnd

Function un.BtPageDone
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    Abort
  ${EndIf}

  nsDialogs::Create 1018
  Pop $0
  !insertmacro BtPaint $0 page

  !insertmacro BtLogo $1 dialog 52 64
  !insertmacro BtText $1 dialog 132 36 "$(BtUninstalled)" $BtFontTitle ink
  !insertmacro BtText $1 dialog 174 28 "$(BtUninstalledText)" $BtFontBody ink2
  !insertmacro BtButton $1 232 184 "$(BtClose)" 1
  ${NSD_OnClick} $1 un.BtNext

  Call un.BtHideButtons
  nsDialogs::Show
  Call un.BtReleaseButton
FunctionEnd
