; The installer for Windows, for NSIS. scripts/windows.sh gives VERSION, APP, LICENSES, ICON, and OUT.
; It installs for one person, so it asks for no administrator.
Unicode true
ManifestDPIAware true
!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh

Name Midmari
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Midmari"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName Midmari
VIAddVersionKey FileDescription Midmari
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright Midmari

!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Midmari"
!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_WELCOMEFINISHPAGE_BITMAP installer.bmp
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_FINISHPAGE_RUN "$INSTDIR\Midmari.exe"
; The page has a second checkbox only for a readme, so the shortcut on the desktop uses it.
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(Desktop)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION AddToDesktop

!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ShowFinish
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Windows picks the language. The first one is for all others.
!insertmacro MUI_LANGUAGE English
!insertmacro MUI_LANGUAGE Arabic
!insertmacro MUI_LANGUAGE French
!insertmacro MUI_LANGUAGE German
!insertmacro MUI_LANGUAGE Turkish
!insertmacro MUI_LANGUAGE SimpChinese
!insertmacro MUI_LANGUAGE Hindi
!insertmacro MUI_LANGUAGE Russian

LangString Running ${LANG_ENGLISH} "Midmari is running. Quit it from its icon in the taskbar, and then choose Retry."
LangString TooOld ${LANG_ENGLISH} "Midmari needs Windows 11."
LangString Desktop ${LANG_ENGLISH} "Create a desktop shortcut"
LangString Running ${LANG_ARABIC} "تطبيق Midmari يعمل الآن. أغلقه من أيقونته في شريط المهام، ثم اختر إعادة المحاولة."
LangString TooOld ${LANG_ARABIC} "يحتاج Midmari إلى نظام Windows 11."
LangString Desktop ${LANG_ARABIC} "إنشاء اختصار على سطح المكتب"
LangString Running ${LANG_FRENCH} "Midmari est en cours d’exécution. Quittez-le depuis son icône dans la barre des tâches, puis choisissez Recommencer."
LangString TooOld ${LANG_FRENCH} "Midmari nécessite Windows 11."
LangString Desktop ${LANG_FRENCH} "Créer un raccourci sur le Bureau"
LangString Running ${LANG_GERMAN} "Midmari läuft noch. Beende die App über ihr Symbol in der Taskleiste und wähle dann „Wiederholen“."
LangString TooOld ${LANG_GERMAN} "Midmari benötigt Windows 11."
LangString Desktop ${LANG_GERMAN} "Desktop-Verknüpfung erstellen"
LangString Running ${LANG_TURKISH} "Midmari çalışıyor. Görev çubuğundaki simgesinden çıkın ve ardından Yeniden Dene’yi seçin."
LangString TooOld ${LANG_TURKISH} "Midmari için Windows 11 gerekir."
LangString Desktop ${LANG_TURKISH} "Masaüstü kısayolu oluştur"
LangString Running ${LANG_SIMPCHINESE} "Midmari 正在运行。请通过任务栏中的图标退出，然后选择“重试”。"
LangString TooOld ${LANG_SIMPCHINESE} "Midmari 需要 Windows 11。"
LangString Desktop ${LANG_SIMPCHINESE} "创建桌面快捷方式"
LangString Running ${LANG_HINDI} "Midmari चल रहा है। टास्कबार में इसके आइकॉन से इसे बंद करें, फिर “पुनः प्रयास करें” चुनें।"
LangString TooOld ${LANG_HINDI} "Midmari के लिए Windows 11 ज़रूरी है।"
LangString Desktop ${LANG_HINDI} "डेस्कटॉप शॉर्टकट बनाएं"
LangString Running ${LANG_RUSSIAN} "Midmari запущен. Закройте его через значок на панели задач и нажмите «Повтор»."
LangString TooOld ${LANG_RUSSIAN} "Для Midmari требуется Windows 11."
LangString Desktop ${LANG_RUSSIAN} "Создать ярлык на рабочем столе"

; The app holds this lock while it runs. The person quits it, because a session can be open.
!macro WaitForQuit un
Function ${un}WaitForQuit
  again:
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "Local\com.midmari.desktop") p .r0'
  ${If} $0 P<> 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "$(Running)" /SD IDCANCEL IDRETRY again
    SetErrorLevel 1
    Quit
  ${EndIf}
FunctionEnd
!macroend
!insertmacro WaitForQuit ""
!insertmacro WaitForQuit "un."

Var NoDesktop

Function AddToDesktop
  CreateShortcut "$DESKTOP\Midmari.lnk" "$INSTDIR\Midmari.exe"
FunctionEnd

Function ShowFinish
  ${If} $NoDesktop == 1
    ${NSD_Uncheck} $mui.FinishPage.ShowReadme
  ${EndIf}
FunctionEnd

Function .onInit
  ${IfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP "$(TooOld)" /SD IDOK
    SetErrorLevel 1
    Quit
  ${EndIf}
  Call WaitForQuit
  ; A person who removed the shortcut does not get it back with an update.
  ${If} ${FileExists} "$INSTDIR\Midmari.exe"
  ${AndIfNot} ${FileExists} "$DESKTOP\Midmari.lnk"
    StrCpy $NoDesktop 1
  ${EndIf}
FunctionEnd

Function un.onInit
  Call un.WaitForQuit
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File "/oname=Midmari.exe" "${APP}"
  File "/oname=Licenses.txt" "${LICENSES}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Midmari.lnk" "$INSTDIR\Midmari.exe"
  WriteRegStr HKCU "${UNINSTALL}" DisplayName Midmari
  WriteRegStr HKCU "${UNINSTALL}" DisplayVersion "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" Publisher Midmari
  WriteRegStr HKCU "${UNINSTALL}" DisplayIcon "$INSTDIR\Midmari.exe"
  WriteRegStr HKCU "${UNINSTALL}" UninstallString '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" QuietUninstallString '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" NoModify 1
  WriteRegDWORD HKCU "${UNINSTALL}" NoRepair 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTALL}" EstimatedSize $0
SectionEnd

; The history, the settings, and the tokens stay for the next time. "Delete everything" in the app removes them.
Section Uninstall
  Delete "$SMPROGRAMS\Midmari.lnk"
  Delete "$DESKTOP\Midmari.lnk"
  Delete "$INSTDIR\Midmari.exe"
  Delete "$INSTDIR\Licenses.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" Midmari
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" Midmari
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\com.midmari.desktop"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
