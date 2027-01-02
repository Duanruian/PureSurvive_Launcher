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
; The optional ESOV1 environment installs the WinFsp driver, which requires
; administrator rights. /CURRENTUSER is available for driver-free test/user
; installs, in which case the WinFsp task is skipped with an explanation.
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline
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
Name: "winfsp"; Description: "安装内置 WinFsp 2.1 驱动（WinFsp - Windows File System Proxy, Copyright (C) Bill Zissimopoulos；ESOV1 反修改需要，需要管理员）"; GroupDescription: "运行环境"; Flags: checkedonce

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
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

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

function WinFspInstalled(): Boolean;
var
  InstallDir: String;
begin
  Result := RegQueryStringValue(HKLM32, 'SOFTWARE\WinFsp', 'InstallDir', InstallDir)
    or RegQueryStringValue(HKLM64, 'SOFTWARE\WinFsp', 'InstallDir', InstallDir);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
  Msi: String;
  Params: String;
  Marker: String;
begin
  if CurStep = ssPostInstall then
  begin
    Marker := ExpandConstant('{app}\esov1\.winfsp-installed-by-setup');
    if WizardIsTaskSelected('winfsp') and not WinFspInstalled() then
    begin
      if not IsAdminInstallMode then
      begin
        MsgBox('当前为无管理员权限的安装，已跳过 WinFsp 驱动。要使用 ESOV1 反修改，请以管理员权限重新运行安装程序并保留“运行环境”任务。', mbError, MB_OK);
      end
      else
      begin
        Msi := ExpandConstant('{app}\esov1\guard\prerequisites\WinFsp-2.1.25156.msi');
        Params := '/i "' + Msi + '" /qn /norestart INSTALLLEVEL=1000 INSTALLDIR="' + ExpandConstant('{app}\esov1\winfsp') + '"';
        if Exec(ExpandConstant('{sysnative}\msiexec.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, ResultCode)
          and ((ResultCode = 0) or (ResultCode = 3010)) then
        begin
          SaveStringToFile(Marker, 'WinFsp was installed by PureSurvive Setup into this directory.', False);
          Log('WinFsp installed into application directory, exit code ' + IntToStr(ResultCode));
        end
        else
        begin
          Log('WinFsp installation failed, exit code ' + IntToStr(ResultCode));
          MsgBox('WinFsp 驱动安装失败（Windows Installer 退出码 ' + IntToStr(ResultCode) + '）。程序本体和 ESOV1 运行时已安装；可稍后以管理员身份运行 ' + Msi + ' 重试。', mbError, MB_OK);
        end;
      end;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if FileExists(ExpandConstant('{app}\esov1\.winfsp-installed-by-setup')) then
    begin
      if Exec(ExpandConstant('{sysnative}\msiexec.exe'), '/x {C79D9B29-3AF0-45B3-9DB9-226F3C2D2204} /qn /norestart', '', SW_HIDE, ewWaitUntilTerminated, ResultCode)
        and ((ResultCode = 0) or (ResultCode = 3010)) then
        DeleteFile(ExpandConstant('{app}\esov1\.winfsp-installed-by-setup'))
      else
        MsgBox('未能自动卸载本安装器安装的 WinFsp（退出码 ' + IntToStr(ResultCode) + '）。请在“应用和功能”中检查 WinFsp，避免留下失效的驱动服务。', mbError, MB_OK);
    end;
  end;
end;
