; Flux's installer for Windows (part 10.9), for Inno Setup 6.7 or newer: its window follows the
; system's light or dark theme. Per user, without administrator rights: Flux goes to
; %LOCALAPPDATA%\Programs\Flux, with a Start menu shortcut, an uninstaller (Flux's settings, projects
; and plugins in %LOCALAPPDATA%\Flux stay) and, if chosen, a shortcut on the desktop and "Open with
; Flux" in the menu of folders. Built by CI next to the zip (.github/workflows/release.yml):
;
;   Place the Microsoft-signed Evergreen bootstrapper in dist\MicrosoftEdgeWebview2Setup.exe.
;   iscc /DVersion=0.3.0 /DArch=x64 scripts\windows\flux.iss
;     dist\app\{Flux.exe,LICENSE.txt} → dist\Flux-0.3.0-windows-x86_64-setup.exe
;
; Arch is the processor Flux.exe was built for: x64 (installs on Windows on ARM too, emulated) or
; arm64. AppDir (what the zip holds) and OutputDir may be given too: absolute, or relative to this
; file's folder. Unsigned: Windows SmartScreen asks once (More info → Run anyway). Updates come over
; the air afterwards (crates/flux-update); a newer installer also installs over an older Flux.
;
; This file is UTF-8 with a byte order mark: the compiler reads the Russian texts right only so.

#if Ver < EncodeVer(6, 7, 0)
  #error Inno Setup 6.7 or newer is needed
#endif
#ifndef Version
  #error Pass the version: iscc /DVersion=X.Y.Z
#endif
#ifndef Arch
  #define Arch "x64"
#endif
#ifndef AppDir
  #define AppDir "..\..\dist\app"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif
#if Arch == "arm64"
  #define ArchName "aarch64"
  #define Architectures "arm64"
#elif Arch == "x64"
  #define ArchName "x86_64"
  #define Architectures "x64compatible"
#else
  #error Arch is x64 or arm64
#endif

[Setup]
; The same for every version and processor: a newer installer updates the installed Flux.
AppId={{83E3E79D-88ED-4703-9005-0B506848A564}
AppName=Flux
AppVersion={#Version}
AppVerName=Flux {#Version}
AppPublisher=Egor Ageev
AppPublisherURL=https://github.com/egor4geev/flux
AppSupportURL=https://github.com/egor4geev/flux/issues
AppUpdatesURL=https://github.com/egor4geev/flux/releases
AppCopyright=Copyright (c) 2026 Egor Ageev
; No administrator: {autopf} is the user's own %LOCALAPPDATA%\Programs, {autoprograms} their
; Start menu, {autodesktop} their desktop, HKA their part of the registry (HKCU).
PrivilegesRequired=lowest
DefaultDirName={autopf}\Flux
DisableProgramGroupPage=yes
ArchitecturesAllowed={#Architectures}
ArchitecturesInstallIn64BitMode={#Architectures}
; Windows 10 1903: the UTF-8 code page of Flux.exe's manifest.
MinVersion=10.0.18362
OutputDir={#OutputDir}
OutputBaseFilename=Flux-{#Version}-windows-{#ArchName}-setup
SetupIconFile=..\..\flux-app\resources\windows\flux.ico
UninstallDisplayIcon={app}\Flux.exe
UninstallDisplayName=Flux
; The window: a picture on the first and the last page, the logo in the corner of the others. Both are
; drawn by scripts/installer-art.swift for every scale of the screen; Setup takes the closest one.
WizardStyle=modern dynamic
WizardImageFile=wizard\poster-*.png
WizardImageFileDynamicDark=wizard\poster-*.png
WizardSmallImageFile=wizard\logo-*.png
WizardSmallImageFileDynamicDark=wizard\logo-*.png
WizardSmallImageBackColor=none
WizardSmallImageBackColorDynamicDark=none
; Welcome, the folder (only the first time), the options, and Flux is installed. The language is
; Windows' own; it is asked only when it's neither English nor Russian.
DisableWelcomePage=no
DisableReadyPage=yes
ShowLanguageDialog=auto
Compression=lzma2/max
SolidCompression=yes
; A running Flux is asked to quit before its files are replaced, and started again after.
CloseApplications=yes
RestartApplications=yes
; "Open with Flux": Explorer re-reads the menus of folders.
ChangesAssociations=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Messages]
en.WelcomeLabel2=Setup will install [name/ver] for you alone: administrator rights aren't needed.%n%nIn Flux, AI agents work on your code next to you. Flux tells you when a new version is out.%n%nIf you already have Flux, your settings, projects and plugins stay as they are.
ru.WelcomeLabel1=Добро пожаловать в установщик [name]
ru.WelcomeLabel2=Программа установит [name/ver] только для вас: права администратора не нужны.%n%nВо Flux над кодом вместе с вами работают ИИ-агенты. О новых версиях Flux сообщит сам.%n%nЕсли Flux у вас уже есть, настройки, проекты и плагины сохранятся.
en.WizardSelectTasks=Options
ru.WizardSelectTasks=Параметры установки
en.SelectTasksDesc=How should [name] fit into Windows?
ru.SelectTasksDesc=Что добавить в Windows вместе с [name]?
en.SelectTasksLabel2=Choose what to add, then click Install.
ru.SelectTasksLabel2=Отметьте нужное и нажмите «Установить».
en.FinishedHeadingLabel=[name] is installed
ru.FinishedHeadingLabel=[name] установлен
en.FinishedLabel=You'll find Flux in the Start menu.
ru.FinishedLabel=Flux есть в меню «Пуск».

[CustomMessages]
en.WebViewInstalling=Installing Microsoft Edge WebView2 for interactive boards...
ru.WebViewInstalling=Устанавливается Microsoft Edge WebView2 для интерактивных досок...
en.WebViewMissing=Interactive boards need Microsoft Edge WebView2. Setup could not install it. Install the WebView2 Runtime when online and restart Flux.
ru.WebViewMissing=Для интерактивных досок нужен Microsoft Edge WebView2. Установить его не удалось. Подключитесь к сети, установите WebView2 Runtime и перезапустите Flux.
en.DesktopTask=Create a Flux shortcut on the desktop
ru.DesktopTask=Создать ярлык Flux на рабочем столе
en.OpenWithFlux=Open with Flux
ru.OpenWithFlux=Открыть в Flux
en.OpenWithFluxTask=Add "Open with Flux" to the menu of folders in Explorer
ru.OpenWithFluxTask=Добавить «Открыть в Flux» в меню папок Проводника

[Tasks]
Name: "desktop"; Description: "{cm:DesktopTask}"
Name: "openwith"; Description: "{cm:OpenWithFluxTask}"

[Files]
Source: "{#OutputDir}\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "{#AppDir}\Flux.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#AppDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; The id Flux sets on its process (flux-app/src/main.rs): its windows group under the
; pinned shortcut, its notifications are Flux's.
Name: "{autoprograms}\Flux"; Filename: "{app}\Flux.exe"; AppUserModelID: "Flux.Flux"
Name: "{autodesktop}\Flux"; Filename: "{app}\Flux.exe"; AppUserModelID: "Flux.Flux"; Tasks: desktop

[Registry]
; A folder's menu, and the menu of a folder's background (inside an open folder).
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenWithFlux}"; Flags: uninsdeletekey; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\Flux.exe"""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Flux.exe"" ""%1"""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux"; ValueType: string; ValueName: ""; ValueData: "{cm:OpenWithFlux}"; Flags: uninsdeletekey; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\Flux.exe"""; Tasks: openwith
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Flux.exe"" ""%V"""; Tasks: openwith
; The box was cleared over an older Flux: its menus go.
Root: HKA; Subkey: "Software\Classes\Directory\shell\Flux"; ValueType: none; Flags: deletekey; Tasks: not openwith
Root: HKA; Subkey: "Software\Classes\Directory\Background\shell\Flux"; ValueType: none; Flags: deletekey; Tasks: not openwith

[Run]
Filename: "{app}\Flux.exe"; Description: "{cm:LaunchProgram,Flux}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; What updates over the air leave in the folder: the previous version's files, moved aside while
; it ran (crates/flux-update, install.rs); they are deleted at Flux's next start anyway.
Type: filesandordirs; Name: "{app}\.flux-old-*"
Type: filesandordirs; Name: "{app}\.flux-new-*"
Type: dirifempty; Name: "{app}"

[Code]
// There is no page to confirm the choice: the options' button is the one that installs. The other pages
// have their own words by the time this is called.
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

// https://learn.microsoft.com/microsoft-edge/webview2/concepts/distribution
function WebViewInstalled: Boolean;
var
  Version: String;
  Key: String;
begin
  Key := 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  Result := RegQueryStringValue(HKLM32, Key, 'pv', Version) and
    (Version <> '') and (Version <> '0.0.0.0');
  if not Result then
    Result := RegQueryStringValue(HKCU, Key, 'pv', Version) and
      (Version <> '') and (Version <> '0.0.0.0');
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ExitCode: Integer;
begin
  if (CurStep <> ssPostInstall) or WebViewInstalled then
    Exit;
  WizardForm.StatusLabel.Caption := CustomMessage('WebViewInstalling');
  WizardForm.FilenameLabel.Caption := '';
  // It is downloaded: how long that takes nobody knows.
  WizardForm.ProgressGauge.Style := npbstMarquee;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'), '/silent /install',
              '', SW_HIDE, ewWaitUntilTerminated, ExitCode) then
    Log('Could not launch WebView2 setup.');
  WizardForm.ProgressGauge.Style := npbstNormal;
  if not WebViewInstalled then
    SuppressibleMsgBox(CustomMessage('WebViewMissing'), mbInformation, MB_OK, IDOK);
end;
