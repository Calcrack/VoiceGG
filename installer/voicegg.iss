; Per-user installer: no administrator rights. Built by build.ps1.
; It never contains the AI model or VB-CABLE: the app itself gets both, with the user's consent.
#define App "VoiceGG"
[Setup]
AppId={{6B0B3B0E-5C1B-4C0B-9E1B-7A2C54D0F6A1}
AppName={#App}
AppVersion={#Version}
AppPublisher=VoiceGG
DefaultDirName={autopf}\{#App}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#Out}
OutputBaseFilename=VoiceGG-Setup-x64
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\VoiceGG.exe
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
CloseApplications=no
LicenseFile={#Files}\LICENSE

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.Startup=Start with Windows (next to the clock, no window)
es.Startup=Iniciar con Windows (junto al reloj, sin ventana)
en.KeepData=Also delete your settings and the copy of the AI model?
es.KeepData=¿Borrar también tus ajustes y la copia del modelo de IA?

[Tasks]
Name: "startup"; Description: "{cm:Startup}"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#App}"; Filename: "{app}\VoiceGG.exe"
Name: "{autodesktop}\{#App}"; Filename: "{app}\VoiceGG.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "VoiceGG"; ValueData: """{app}\VoiceGG.exe"" --background"; Tasks: startup

[Run]
Filename: "{app}\VoiceGG.exe"; Description: "{cm:LaunchProgram,{#App}}"; Flags: nowait postinstall skipifsilent

[Code]
const RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

procedure QuitApp;
var Code: Integer;
begin
  if FileExists(ExpandConstant('{app}\VoiceGG.exe')) then
    Exec(ExpandConstant('{app}\VoiceGG.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  QuitApp;
  Result := '';
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var Command: String;
begin
  if Step = usUninstall then begin
    QuitApp;
    { Only our own entry: another copy of VoiceGG may have registered itself. }
    if RegQueryStringValue(HKCU, RunKey, 'VoiceGG', Command) then
      if Pos(Lowercase(ExpandConstant('{app}\')), Lowercase(Command)) > 0 then
        RegDeleteValue(HKCU, RunKey, 'VoiceGG');
  end;
  if (Step = usPostUninstall) and not UninstallSilent then
    if DirExists(ExpandConstant('{localappdata}\VoiceGG')) then
      if MsgBox(CustomMessage('KeepData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(ExpandConstant('{localappdata}\VoiceGG'), True, True, True);
end;
