#define AppName "bzip"
#define AppPublisher "bzip"
#define AppCopyright "Copyright (c) 2026 bzip. Based on NanaZip and 7-Zip."
#define AppURL "https://github.com/brouzb/bzip"
#define AppExeName "bzip.exe"
#define AppGuiExeName "NanaZip.Universal.Windows.exe"
#define AppCliExeName "NanaZip.Universal.Console.exe"

#ifndef AppVersion
#define AppVersion "1.3.0"
#endif

#ifndef RepoRoot
#define RepoRoot ".."
#endif

#define X64DirectBinariesDir RepoRoot + "\Output\Binaries\Release\x64"

[Setup]
AppId={{A7C3E2B1-9F44-4D8E-B2A5-6E1D8C3F9A04}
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
SetupIconFile={#RepoRoot}\Assets\bzip.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Archive Manager Setup
OutputBaseFilename=bzip_Setup_{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0.17763
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes
ChangesAssociations=yes
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "associate"; Description: "Associate .zip, .7z, and .rar files with bzip"; GroupDescription: "Windows Integration:"
Name: "contextmenu"; Description: "Add bzip menu (Extract / Compress & Encrypt) to Explorer right-click menu"; GroupDescription: "Windows Integration:"
Name: "addtopath"; Description: "Add bzip CLI to system PATH"; GroupDescription: "System Integration:"; Flags: unchecked

[Files]
Source: "{#X64DirectBinariesDir}\NanaZip.exe"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\{#AppCliExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\{#AppGuiExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\K7Base.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\K7User.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\NanaZip.Core.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\NanaZip.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\NanaZip.ZS.Codecs.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#X64DirectBinariesDir}\*.sfx"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#RepoRoot}\License.md"; DestDir: "{app}"; DestName: "License.txt"; Flags: ignoreversion
Source: "{#RepoRoot}\README.md"; DestDir: "{app}"; DestName: "ReadMe.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
; Clean up previous NanaZip test context menus if present
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\NanaZipMenu"; Flags: deletekey dontcreatekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\NanaZipMenu"; Flags: deletekey dontcreatekey
Root: HKA; Subkey: "SOFTWARE\Classes\NanaZip.Archive"; Flags: deletekey dontcreatekey
Root: HKA; Subkey: "SOFTWARE\NanaZip"; Flags: deletekey dontcreatekey
Root: HKA; Subkey: "SOFTWARE\RegisteredApplications"; ValueName: "NanaZip"; Flags: deletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.zip\OpenWithProgids"; ValueName: "NanaZip.Archive"; Flags: deletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.7z\OpenWithProgids"; ValueName: "NanaZip.Archive"; Flags: deletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.rar\OpenWithProgids"; ValueName: "NanaZip.Archive"; Flags: deletevalue

; App Paths
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\bzip.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\bzip.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\bzipc.exe"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppCliExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\bzipc.exe"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey

; ProgID & Capabilities for Windows 10/11 Default Apps / Open With
Root: HKA; Subkey: "SOFTWARE\Classes\bzip.Archive"; ValueType: string; ValueName: ""; ValueData: "bzip Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\bzip.Archive\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExeName},0"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\bzip.Archive\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\bzip\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "bzip"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\bzip\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "bzip Archive Manager"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\bzip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".zip"; ValueData: "bzip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\bzip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".7z"; ValueData: "bzip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\bzip\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rar"; ValueData: "bzip.Archive"; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\RegisteredApplications"; ValueType: string; ValueName: "bzip"; ValueData: "SOFTWARE\bzip\Capabilities"; Flags: uninsdeletevalue

; OpenWithProgids
Root: HKA; Subkey: "SOFTWARE\Classes\.zip\OpenWithProgids"; ValueType: string; ValueName: "bzip.Archive"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.7z\OpenWithProgids"; ValueType: string; ValueName: "bzip.Archive"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.rar\OpenWithProgids"; ValueType: string; ValueName: "bzip.Archive"; ValueData: ""; Flags: uninsdeletevalue

; Direct file associations
Root: HKA; Subkey: "SOFTWARE\Classes\.zip"; ValueType: string; ValueName: ""; ValueData: "bzip.Archive"; Tasks: associate; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.7z"; ValueType: string; ValueName: ""; ValueData: "bzip.Archive"; Tasks: associate; Flags: uninsdeletevalue
Root: HKA; Subkey: "SOFTWARE\Classes\.rar"; ValueType: string; ValueName: ""; ValueData: "bzip.Archive"; Tasks: associate; Flags: uninsdeletevalue

; Cascading Context Menu for Files
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu"; ValueType: string; ValueName: "MUIVerb"; ValueData: "bzip"; Tasks: contextmenu; Flags: deletekey uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExeName}"",0"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu"; ValueType: string; ValueName: "SubCommands"; ValueData: ""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\01open"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Open archive"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\01open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExeName}"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\02extracthere"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract Here"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\02extracthere\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\03extractfolder"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract to subfolder"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\03extractfolder\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x ""%1"" -o*"; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\04extractdlg"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Extract files..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\04extractdlg\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" x -ad ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\05compresszip"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .zip"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\05compresszip\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\06compresszippass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\06compresszippass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-zip-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\07compress7z"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .7z"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\07compress7z\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -t7z ""%1.7z"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\08compress7zpass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "7zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\08compress7zpass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-7z-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\09compress"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Add to archive (ZIP / 7z / Encrypt)..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\*\shell\bzipMenu\shell\09compress\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip -ad ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

; Cascading Context Menu for Folders
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu"; ValueType: string; ValueName: "MUIVerb"; ValueData: "bzip"; Tasks: contextmenu; Flags: deletekey uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#AppExeName}"",0"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu"; ValueType: string; ValueName: "SubCommands"; ValueData: ""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\01compresszip"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .zip"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\01compresszip\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\02compresszippass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\02compresszippass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-zip-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\03compress7z"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Compress to .7z"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\03compress7z\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -t7z ""%1.7z"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\04compress7zpass"; ValueType: string; ValueName: "MUIVerb"; ValueData: "7zip with pass"; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\04compress7zpass\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" --k7-7z-pass ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\05compress"; ValueType: string; ValueName: "MUIVerb"; ValueData: "Add to archive (ZIP / 7z / Encrypt)..."; Tasks: contextmenu; Flags: uninsdeletekey
Root: HKA; Subkey: "SOFTWARE\Classes\Directory\shell\bzipMenu\shell\05compress\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppGuiExeName}"" a -tzip -ad ""%1.zip"" ""%1"""; Tasks: contextmenu; Flags: uninsdeletekey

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