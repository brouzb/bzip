#ifndef SourceDir
  #define SourceDir "D:\vs-code\_bziprust_work\dist\bzip_v2.0.1_Portable_x64"
#endif

[Setup]
AppId={{A7C3E2B1-9F44-4D8E-B2A5-6E1D8C3F9A04}
AppName=bzip
AppVersion=2.0.1
AppVerName=bzip 2.0.1
AppPublisher=Behrouz Rouzbehani (brouzb)
AppPublisherURL=https://github.com/brouzb/bzip
AppSupportURL=https://github.com/brouzb/bzip/issues
DefaultDirName={autopf}\bzip
DefaultGroupName=bzip
UninstallDisplayIcon={app}\bzip.exe
SetupIconFile=..\assets\bzip.ico
LicenseFile=..\LICENSE
OutputBaseFilename=bzip_Setup_v2.0.1_x64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
PrivilegesRequired=admin
ChangesAssociations=yes
CloseApplications=force

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked
Name: "shellmenu"; Description: "Integrate unified 'bzip' menu in Windows Explorer right-click menu"; GroupDescription: "Windows Integration:"

[InstallDelete]
; Clean leftover v1.x NanaZip binaries when upgrading in-place over C:\Program Files\bzip
Type: files; Name: "{app}\K7Base.dll"
Type: files; Name: "{app}\K7User.dll"
Type: files; Name: "{app}\NanaZip.Codecs.dll"
Type: files; Name: "{app}\NanaZip.Core.dll"
Type: files; Name: "{app}\NanaZip.Core.Console.sfx"
Type: files; Name: "{app}\NanaZip.Core.Windows.sfx"
Type: files; Name: "{app}\NanaZip.Universal.Console.exe"
Type: files; Name: "{app}\NanaZip.Universal.Windows.exe"
Type: files; Name: "{app}\NanaZip.ZS.Codecs.dll"
Type: files; Name: "{app}\License.txt"
Type: files; Name: "{app}\ReadMe.txt"

[Files]
Source: "{#SourceDir}\bzip.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\UnRAR64.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\7z.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD_PARTY_NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\bzip"; Filename: "{app}\bzip.exe"
Name: "{group}\Uninstall bzip"; Filename: "{uninstallexe}"
Name: "{autodesktop}\bzip"; Filename: "{app}\bzip.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\bzip.exe"; Parameters: "--register-shell --all-users"; Flags: runhidden waituntilterminated; Tasks: shellmenu
Filename: "{app}\bzip.exe"; Description: "Launch bzip 2.0"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\bzip.exe"; Parameters: "--unregister-shell"; Flags: runhidden waituntilterminated; RunOnceId: "bzipUnregShell"

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  OldUninst: String;
  ResultCode: Integer;
begin
  if CurStep = ssInstall then
  begin
    // Silently remove the temporary parallel `bzip 2.0` test installation if present
    if RegQueryStringValue(
      HKLM,
      'SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{8E9A4B21-6C3D-4F12-9A77-B21F20000001}_is1',
      'UninstallString',
      OldUninst
    ) then
    begin
      OldUninst := RemoveQuotes(OldUninst);
      if FileExists(OldUninst) then
        Exec(OldUninst, '/VERYSILENT /NORESTART /SUPPRESSMSGBOXES', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    end;
  end;
end;