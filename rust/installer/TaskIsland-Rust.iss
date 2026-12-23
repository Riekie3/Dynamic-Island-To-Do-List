; TaskIsland (Rust preview) installer (Inno Setup 6), made from installer\TaskIsland.iss. Per-user, no administrator rights.
; It is its own program entry, name and folder, so it sits beside an installed TaskIsland and cannot change it.
; Build (after  tools\check.ps1 -Release):  ISCC.exe rust\installer\TaskIsland-Rust.iss   -> rust\target\installer\
; No "Start with Windows" entry is written or removed here, and nothing is force-closed.

#define AppVersion "2.0.0"
#define AppTitle "TaskIsland (Rust preview)"
#define AppExe "TaskIslandRust.exe"
#define SourceDir "..\target\release"
#define DataDir "{localappdata}\TaskIsland-RustDev"

[Setup]
AppId={{1803E280-79F5-448F-B578-A8DCBEBB6D80}
AppName={#AppTitle}
AppVersion={#AppVersion}
AppVerName={#AppTitle} {#AppVersion}
AppPublisher=RieSources
AppPublisherURL=https://rie-sources.com
AppSupportURL=https://github.com/Riekie3/Dynamic-Island-To-Do-List
AppCopyright=Copyright (C) 2026 RieSources
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\TaskIslandRustPreview
DisableProgramGroupPage=yes
DisableReadyPage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
CloseApplications=yes
RestartApplications=no
SetupIconFile=..\..\src\TaskIsland.App\Assets\TaskIsland.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppTitle}
WizardStyle=modern
ShowLanguageDialog=no
OutputDir=..\target\installer
OutputBaseFilename=TaskIsland-Rust-Preview-Setup-{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
VersionInfoCompany=RieSources
VersionInfoDescription=TaskIsland (Rust preview) Setup
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#AppTitle}
VersionInfoCopyright=Copyright (C) 2026 RieSources
LicenseFile=..\..\LICENSE

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
; The program, the C# logic and SQLite; the licences travel with them.
Source: "{#SourceDir}\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\TaskIsland.Brain.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\e_sqlite3.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppTitle}"; Filename: "{app}\{#AppExe}"; Comment: "Dynamic Island style to-do list (Rust preview)"
Name: "{autodesktop}\{#AppTitle}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppTitle}"; Flags: nowait postinstall skipifsilent

[Code]
// The preview's own tasks and backups. Kept unless the user says Yes (default No; a silent uninstall keeps them too).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{#DataDir}');
    if DirExists(DataDir) then
      if SuppressibleMsgBox('Also delete the tasks and backups of the preview?' + #13#10#13#10 + DataDir,
        mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
        DelTree(DataDir, True, True, True);
  end;
end;
