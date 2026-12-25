#ifndef AppVersion
  #error Pass the version: ISCC /DAppVersion=x.y.z installer\capta.iss
#endif

#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#define AppWindow "capta.app"
#define MakeWay 32789
#define MadeWay 1
#define AbortIfHung 2
#define AnswerWait 5000
#define LeavingTries 100
#define LeavingStep 100

[Setup]
AppId={{27F1BC10-9E12-4E4A-AD6A-147D48B86149}
AppName=capta
AppVersion={#AppVersion}
AppVerName=capta {#AppVersion}
UninstallDisplayName=capta
AppPublisher=Matheus Boeira Dias
AppPublisherURL=https://github.com/matheusboeira/capta
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={autopf}\capta
DisableDirPage=yes
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=no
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
english.StillOpen=capta is still open. Save your drawings, finish the recording or close capta, then try again.
brazilianportuguese.StillOpen=O capta ainda está aberto. Salve os desenhos, termine a gravação ou feche o capta e tente de novo.
english.RemoveSettings=Also remove capta's settings?
brazilianportuguese.RemoveSettings=Remover também as configurações do capta?

[Tasks]
Name: "startup"; Description: "{cm:StartWithWindows}"; Check: IsFirstInstall

[Files]
Source: "..\target\release\capta.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}\licenses"; DestName: "GPL-3.0.txt"; Flags: ignoreversion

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
Type: filesandordirs; Name: "{localappdata}\capta\reader"
Type: dirifempty; Name: "{localappdata}\capta"

[Code]
function SendMessageTimeout(Window: HWND; Msg, WParam, LParam, Flags, Timeout: Cardinal; var Answer: Cardinal): Cardinal;
  external 'SendMessageTimeoutW@user32.dll stdcall';

function IsFirstInstall: Boolean;
begin
  Result := WizardForm.PrevAppDir = '';
end;

function IsInUse(FileName: String): Boolean;
begin
  Result := False;

  if not FileExists(FileName) then
    Exit;

  try
    TFileStream.Create(FileName, fmOpenReadWrite or fmShareExclusive).Free;
  except
    Result := True;
  end;
end;

function MakesWay: Boolean;
var
  Answer: Cardinal;
begin
  Answer := 0;
  SendMessageTimeout(FindWindowByClassName('{#AppWindow}'), {#MakeWay}, 0, 0, {#AbortIfHung}, {#AnswerWait}, Answer);
  Result := Answer = {#MadeWay};
end;

function HasLeft: Boolean;
var
  Tries: Integer;
begin
  Result := not IsInUse(ExpandConstant('{app}\capta.exe'));

  if Result or not MakesWay then
    Exit;

  for Tries := 1 to {#LeavingTries} do
  begin
    Sleep({#LeavingStep});
    Result := not IsInUse(ExpandConstant('{app}\capta.exe'));

    if Result then
      Exit;
  end;
end;

procedure WaitForCaptaToLeave;
begin
  while not HasLeft do
    if SuppressibleMsgBox(CustomMessage('StillOpen'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
      Abort;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    WaitForCaptaToLeave;
end;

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
  if CurUninstallStep = usUninstall then
    WaitForCaptaToLeave;

  if CurUninstallStep <> usPostUninstall then
    Exit;

  RemoveStartupEntry;

  if UninstallSilent then
    Exit;

  if MsgBox(CustomMessage('RemoveSettings'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\capta');
end;
