#ifndef AppVersion
  #define AppVersion "0.2.3"
#endif

#define AppName "PureSurvive"
#define AppPublisher "PureSurvive"
#define AppExeName "PureSurvive.exe"
#define InstallerName "PureSurvive-Setup-x64"
#define ProjectRoot ".."

[Setup]
; A stable AppId is required for in-place updates and a single uninstall entry.
AppId={{9C6B32FA-4BC1-4A8B-9DE7-51B6D8FBAE20}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
DefaultDirName={code:GetDefaultInstallDir}
AppendDefaultDirName=no
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#ProjectRoot}\artifacts\installer
OutputBaseFilename={#InstallerName}
SetupIconFile={#ProjectRoot}\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
LicenseFile={#ProjectRoot}\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
CloseApplicationsFilter={#AppExeName}
RestartApplications=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
AllowNoIcons=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加任务"; Flags: unchecked

[Files]
Source: "{#ProjectRoot}\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "{#ProjectRoot}\release\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "{#ProjectRoot}\release\minecraft-launcher-lib-LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProjectRoot}\release\esov1\*"; DestDir: "{app}\esov1"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#ProjectRoot}\LICENSE"; DestDir: "{app}"; DestName: "LICENSE-PureSurvive.txt"; Flags: ignoreversion
Source: "installed.marker"; DestDir: "{app}"; DestName: ".installed"; Flags: ignoreversion

[Dirs]
; User data lives beside the app in whole-portable layout. Updates/uninstall
; must never delete it.
Name: "{app}\data"; Flags: uninsneveruninstall

[Icons]
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Description: "启动 {#AppName}"; Flags: nowait postinstall; Check: ShouldRunApp

[UninstallDelete]
Type: filesandordirs; Name: "{app}\esov1"

[Code]
function GetDriveTypeW(lpRootPathName: String): UINT;
  external 'GetDriveTypeW@kernel32.dll stdcall';

function GetDefaultInstallDir(Param: String): String;
var
  I: Integer;
  Drive: String;
begin
  // The default must not be on the Windows system drive. Start at D: and
  // choose the first fixed local disk; the user can still change it in the
  // directory page, and updates reuse the existing installation directory.
  for I := Ord('D') to Ord('Z') do
  begin
    Drive := Chr(I) + ':\';
    if GetDriveTypeW(Drive) = 3 then
    begin
      Result := Drive + '{#AppName}';
      exit;
    end;
  end;
  // No non-system fixed drive exists. Keep a visible non-C default so the
  // directory page requires an explicit user choice on such machines.
  Result := 'D:\{#AppName}';
end;

function ShouldRunApp(): Boolean;
begin
  Result := (not WizardSilent) or (ExpandConstant('{param:relaunch|0}') = '1');
end;
