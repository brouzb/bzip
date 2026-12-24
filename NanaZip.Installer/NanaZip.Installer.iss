#define AppName "NanaZip"
#define AppPublisher "M2-Team"
#define AppCopyright "© M2-Team and Contributors. All rights reserved."
#define AppURL "https://github.com/M2Team/NanaZip"
#define AppExeName "NanaZip.exe"
#define AppGuiExeName "NanaZip.Universal.Windows.exe"
#define AppCliExeName "NanaZip.Universal.Console.exe"

#ifndef AppVersion
#define AppVersion "7.0.0.0"
#endif

#ifndef RepoRoot
#define RepoRoot ".."
#endif

#define X64DirectBinariesDir RepoRoot + "\Output\Binaries\Release\x64"
#define ARM64DirectBinariesDir RepoRoot + "\Output\Binaries\Release\ARM64"

#ifexist ARM64DirectBinariesDir + "\NanaZip.exe"
#define HasARM64Binaries 1
#else
#define HasARM64Binaries 0
#endif

[Setup]
AppId={{8D4F63D8-4E6B-4C8A-9B3E-2F1E5A7B9C0D}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}
AppCopyright={#AppCopyright}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
AllowNoIcons=yes
LicenseFile={#RepoRoot}\License.md
SetupIconFile={#RepoRoot}\Assets\NanaZip.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
VersionInfoVersion={#AppVersion}
OutputBaseFilename=NanaZip_Setup_{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0.19041
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
#if HasARM64Binaries
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
ChangesEnvironment=yes
ChangesAssociations=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate"; Description: "Associate .zip, .7z, and .rar files with NanaZip"; GroupDescription: "Windows Integration:"
Name: "contextmenu"; Description: "Add NanaZip menu (Extract / Compress & Encrypt) to Explorer right-click menu"; GroupDescription: "Windows Integration:"
Name: "addtopath"; Description: "Add NanaZip CLI to system PATH"; GroupDescription: "System Integration:"; Flags: unchecked

[Files]
#if HasARM64Binaries
  #define X64Check "IsX64OS"
#else
  #define X64Check "IsX64Compatible"
#endif

#ifexist X64DirectBinariesDir + "\NanaZip.exe"
Source: "{#X64DirectBinariesDir}\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\{#AppCliExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\{#AppGuiExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\K7Base.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\K7User.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\NanaZip.Core.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\NanaZip.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\NanaZip.ZS.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: {#X64Check}
Source: "{#X64DirectBinariesDir}\*.sfx"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist; Check: {#X64Check}
#endif

#if HasARM64Binaries
Source: "{#ARM64DirectBinariesDir}\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\{#AppCliExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\{#AppGuiExeName}"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\K7Base.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\K7User.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\NanaZip.Core.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\NanaZip.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\NanaZip.ZS.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion; Check: IsARM64
Source: "{#ARM64DirectBinariesDir}\*.sfx"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist; Check: IsARM64
#endif

Source: "{#RepoRoot}\License.md"; DestDir: "{app}"; DestName: "License.txt"; Flags: ignoreversion
Source: "{#RepoRoot}\ReadMe.md"; DestDir: "{app}"; DestName: "ReadMe.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
; App Paths
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\NanaZip.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\NanaZip.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\NanaZipC.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppCliExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\NanaZipC.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey

; ProgID & Capabilities for Windows 10/11 Default Apps / Open With
Root: HKA; Subkey: "SOFTWARE\Classes\NanaZip.Archive"; ValueType: string; ValueName: ""; ValueData: "NanaZip Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\NanaZip.Archive\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExeName},0"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\NanaZip.Archive\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\NanaZip\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "NanaZip"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\NanaZip\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "NanaZip File Archiver"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\NanaZip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".zip"; ValueData: "NanaZip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\NanaZip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".7z"; ValueData: "NanaZip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\NanaZip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rar"; ValueData: "NanaZip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\RegisteredApplications"; ValueType: string; ValueName: "NanaZip"; ValueData: "SOFTWARE\NanaZip\Capabilities"; Flags: uninsdeletevalue

; OpenWithProgids
Root: HKA; Subkey: "SOFTWARE\Classes\.zip\OpenWithProgids"; ValueType: string; ValueName: "NanaZip.Archive"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.7z\OpenWithProgids"; ValueType: string; ValueName: "NanaZip.Archive"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.rar\OpenWithProgids"; ValueType: string; ValueName: "NanaZip.Archive"; ValueData: ""; Flags: uninsdeletevalue

; Direct file associations (takes effect when UserChoice is not locked)
Root: HKA; Subkey: "SOFTWARE\Classes\.zip"; ValueType: string; ValueName: ""; ValueData: "NanaZip.Archive"; Tasks: associate; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.7z"; ValueType: string; ValueName: ""; ValueData: "NanaZip.Archive"; Tasks: associate; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.rar"; ValueType: string; ValueName: ""; ValueData: "NanaZip.Archive"; Tasks: associate; Flags: uninsdeletevalue

; Cascading Context Menu for Files (Open / Extract / Compress / Compress with Pass)
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu"; ValueType: string; ValueName: "MUIVerb"; ValueData: "NanaZip"; Tasks: contextmenu; Flags: deletekey uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExeName}"",0"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu"; ValueType: string; ValueName: "SubCommands"; ValueData: ""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\01open"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Open archive"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\01open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\02extracthere"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract Here"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\02extracthere\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\03extractfolder"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract to subfolder"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\03extractfolder\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x ""%1"" -o*"; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\04extractdlg"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract files..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\04extractdlg\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x -ad ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\05compresszip"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .zip"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\05compresszip\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\06compresszippass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\06compresszippass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-zip-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\07compress7z"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .7z"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\07compress7z\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -t7z ""%1.7z"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\08compress7zpass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "7zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\08compress7zpass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-7z-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\09compress"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Add to archive (ZIP / 7z / Encrypt)..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu\shell\09compress\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip -ad ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

; Context Menu for Folders (Compress / Compress with Pass)
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu"; ValueType: string; ValueName: "MUIVerb"; ValueData: "NanaZip"; Tasks: contextmenu; Flags: deletekey uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExeName}"",0"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu"; ValueType: string; ValueName: "SubCommands"; ValueData: ""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\01compresszip"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .zip"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\01compresszip\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\02compresszippass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\02compresszippass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-zip-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\03compress7z"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .7z"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\03compress7z\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -t7z ""%1.7z"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\04compress7zpass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "7zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\04compress7zpass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-7z-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\05compress"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Add to archive (ZIP / 7z / Encrypt)..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu\shell\05compress\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip -ad ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

; Optional PATH environment variable
Root: HKLM; Subkey: "SYSTEM\CurrentControlSet\Control\Session Manager\Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: addtopath; Check: IsAdminInstallMode and NeedsAddPath(ExpandConstant('{app}'))
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; Tasks: addtopath; Check: (not IsAdminInstallMode) and NeedsAddPath(ExpandConstant('{app}'))

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
function NeedsAddPath(Param: string): boolean;
var
  OrigPath: string;
  RegRoot: Integer;
  RegKey: string;
begin
  if IsAdminInstallMode then
  begin
    RegRoot := HKEY_LOCAL_MACHINE;
    RegKey := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  end
  else
  begin
    RegRoot := HKEY_CURRENT_USER;
    RegKey := 'Environment';
  end;

  if not RegQueryStringValue(RegRoot, RegKey, 'Path', OrigPath) then
  begin
    Result := True;
    exit;
  end;

  Result := Pos(';' + Uppercase(Param) + ';', ';' + Uppercase(OrigPath) + ';') = 0;
end;

procedure RemovePathEntry(EntryToRemove: string);
var
  OrigPath, UpperPath, UpperEntry, NewPath: string;
  RegRoot, P: Integer;
  RegKey: string;
begin
  if IsAdminInstallMode then
  begin
    RegRoot := HKEY_LOCAL_MACHINE;
    RegKey := 'SYSTEM\CurrentControlSet\Control\Session Manager\Environment';
  end
  else
  begin
    RegRoot := HKEY_CURRENT_USER;
    RegKey := 'Environment';
  end;

  if not RegQueryStringValue(RegRoot, RegKey, 'Path', OrigPath) then
    exit;

  UpperPath := ';' + Uppercase(OrigPath) + ';';
  UpperEntry := ';' + Uppercase(EntryToRemove) + ';';
  P := Pos(UpperEntry, UpperPath);
  if P = 0 then
    exit;

  NewPath := OrigPath;
  if P = 1 then
  begin
    Delete(NewPath, 1, Length(EntryToRemove));
    if (Length(NewPath) > 0) and (NewPath[1] = ';') then
      Delete(NewPath, 1, 1);
  end
  else
  begin
    Delete(NewPath, P - 1, Length(EntryToRemove) + 1);
  end;

  RegWriteExpandStringValue(RegRoot, RegKey, 'Path', NewPath);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    RemovePathEntry(ExpandConstant('{app}'));
  end;
end;