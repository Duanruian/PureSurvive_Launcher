#requires -Version 5.1
<#
.SYNOPSIS
  Build the PureSurvive Windows installer from release\ and Inno Setup 6.7+.

.DESCRIPTION
  Set ISCC to iscc.exe if it is not on PATH or installed in the default per-user
  location. The output is artifacts\installer\PureSurvive-Setup-x64.exe plus .sha256.
  Run package.ps1 first to stage release\ (it must contain the real helper build).
#>
param(
    [string]$Iscc = $env:ISCC
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent $PSScriptRoot
$config = Get-Content -LiteralPath (Join-Path $repo 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$version = [string]$config.version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Unexpected app version: $version" }

$required = @(
    (Join-Path $repo 'release\PureSurvive.exe'),
    (Join-Path $repo 'release\WebView2Loader.dll'),
    (Join-Path $repo 'release\esov1\guard\Eso.Studio.exe'),
    (Join-Path $repo 'release\esov1\guard\coreclr.dll'),
    (Join-Path $repo 'release\esov1\guard\licenses\source\src\Eso.Core\Eso.Core.csproj'),
    (Join-Path $repo 'release\esov1\guard\prerequisites\WinFsp-2.1.25156.msi')
)
foreach ($file in $required) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        throw "Missing release input: $file. Run package.ps1 with the real helper first."
    }
}

if (-not $Iscc) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $Iscc = $candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
}
if (-not $Iscc -or -not (Test-Path -LiteralPath $Iscc -PathType Leaf)) {
    $cmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($cmd) { $Iscc = $cmd.Source }
}
if (-not $Iscc -or -not (Test-Path -LiteralPath $Iscc -PathType Leaf)) {
    throw 'ISCC.exe not found. Install Inno Setup 6.7+ or set ISCC to its full path.'
}

$script = Join-Path $PSScriptRoot 'PureSurvive.iss'
& $Iscc "/DAppVersion=$version" $script
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
$installer = Join-Path $repo 'artifacts\installer\PureSurvive-Setup-x64.exe'
if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) { throw "Installer was not created: $installer" }
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $installer).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$installer.sha256", "$hash  PureSurvive-Setup-x64.exe`n", [Text.UTF8Encoding]::new($false))
Write-Output "installer=$installer"
Write-Output "version=$version size=$((Get-Item -LiteralPath $installer).Length) sha256=$hash"
