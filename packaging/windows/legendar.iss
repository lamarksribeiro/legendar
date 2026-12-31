; Installer for one user: no administrator, no prompt. Run by build.ps1.
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{6C3B7C4E-3D0B-4C57-9E0B-6B0C8B0E6F1A}
AppName=Legendar
AppVersion={#Version}
AppVerName=Legendar {#Version}
AppPublisher=Legendar
AppPublisherURL=https://github.com/lamarksribeiro/legendar
VersionInfoVersion={#Version}
DefaultDirName={autopf}\Legendar
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
SourceDir=..\..
OutputDir=dist
OutputBaseFilename=Legendar-Setup-{#Version}
SetupIconFile=assets\icons\legendar.ico
UninstallDisplayIcon={app}\legendar.exe
WizardStyle=modern
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes
ChangesAssociations=yes
ChangesEnvironment=yes
CloseApplications=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "pt"; MessagesFile: "compiler:Languages\Portuguese.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[CustomMessages]
en.Terminal=Use “legendar” in the terminal
ptbr.Terminal=Usar “legendar” no terminal
pt.Terminal=Usar “legendar” no terminal
es.Terminal=Usar «legendar» en la terminal
fr.Terminal=Utiliser « legendar » dans le terminal
it.Terminal=Usare “legendar” nel terminale
de.Terminal=„legendar“ im Terminal verwenden
en.Models=Also delete the language models that Legendar downloaded?
ptbr.Models=Apagar também os modelos de idioma que o Legendar baixou?
pt.Models=Apagar também os modelos de idioma que o Legendar descarregou?
es.Models=¿Borrar también los modelos de idioma que descargó Legendar?
fr.Models=Supprimer aussi les modèles de langue téléchargés par Legendar ?
it.Models=Eliminare anche i modelli linguistici scaricati da Legendar?
de.Models=Auch die von Legendar heruntergeladenen Sprachmodelle löschen?

[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"
Name: "path"; Description: "{cm:Terminal}"; Flags: unchecked

[Files]
Source: "dist\Legendar\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Legendar"; Filename: "{app}\legendar.exe"
Name: "{autodesktop}\Legendar"; Filename: "{app}\legendar.exe"; Tasks: desktop

[Registry]
; "Open with", without taking over any file type
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Legendar"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\shell\open\command"; ValueType: string; ValueData: """{app}\legendar.exe"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mkv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mov"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".avi"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".m4v"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".ts"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".m2ts"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mpg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mpeg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".wmv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".flv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".ogv"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".3gp"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".m3u8"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".m3u"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".aac"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""
Root: HKCU; Subkey: "Software\Classes\Applications\legendar.exe\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: path; Check: NotInPath

[Run]
Filename: "{app}\legendar.exe"; Description: "{cm:LaunchProgram,Legendar}"; Flags: nowait postinstall skipifsilent

[Code]
function UserPath: String;
begin
  if not RegQueryStringValue(HKCU, 'Environment', 'Path', Result) then Result := '';
end;

function NotInPath: Boolean;
begin
  Result := Pos(';' + Uppercase(ExpandConstant('{app}')) + ';', ';' + Uppercase(UserPath) + ';') = 0;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Path, Models: String;
begin
  if Step <> usPostUninstall then exit;
  Path := UserPath;
  if StringChangeEx(Path, ';' + ExpandConstant('{app}'), '', True) > 0 then
    RegWriteExpandStringValue(HKCU, 'Environment', 'Path', Path);
  Models := ExpandConstant('{localappdata}\legendar\models');
  if DirExists(Models) and (SuppressibleMsgBox(CustomMessage('Models'), mbConfirmation, MB_YESNO, IDNO) = IDYES) then
    DelTree(Models, True, True, True);
end;
