#ifndef AppVersion
  #error Pass the version: ISCC /DAppVersion=x.y.z installer\capta.iss
#endif

#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"

[Setup]
AppId={{27F1BC10-9E12-4E4A-AD6A-147D48B86149}
AppName=capta
AppVersion={#AppVersion}
AppVerName=capta {#AppVersion}
AppPublisher=Matheus Boeira Dias
AppPublisherURL=https://github.com/matheusboeira/capta
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={autopf}\capta
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=force
CloseApplicationsFilter=capta.exe
RestartApplications=no
SetupIconFile=..\assets\capta.ico
UninstallDisplayIcon={app}\capta.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\target\release
OutputBaseFilename=capta-setup

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[CustomMessages]
english.StartWithWindows=Start capta with Windows
brazilianportuguese.StartWithWindows=Iniciar o capta com o Windows
english.RemoveSettings=Also remove capta's settings?
brazilianportuguese.RemoveSettings=Remover também as configurações do capta?

[Tasks]
Name: "startup"; Description: "{cm:StartWithWindows}"

[Files]
Source: "..\target\release\capta.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\capta"; Filename: "{app}\capta.exe"

[Registry]
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "capta"; ValueData: """{app}\capta.exe"""; Tasks: startup

[Run]
Filename: "{app}\capta.exe"; Description: "{cm:LaunchProgram,capta}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\capta.exe.new"
Type: files; Name: "{app}\capta.exe.old"
Type: filesandordirs; Name: "{localappdata}\capta\copies"
Type: filesandordirs; Name: "{localappdata}\capta\drawings"
Type: filesandordirs; Name: "{localappdata}\capta\edits"
Type: dirifempty; Name: "{localappdata}\capta"

[Code]
procedure RemoveStartupEntry;
var
  Command: String;
begin
  if not RegQueryStringValue(HKCU, '{#RunKey}', 'capta', Command) then
    Exit;

  if CompareText(Command, '"' + ExpandConstant('{app}') + '\capta.exe"') = 0 then
    RegDeleteValue(HKCU, '{#RunKey}', 'capta');
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep <> usPostUninstall then
    Exit;

  RemoveStartupEntry;

  if UninstallSilent then
    Exit;

  if MsgBox(CustomMessage('RemoveSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\capta');
end;
