$ErrorActionPreference='Stop'
$exe=Get-Item "$PSScriptRoot/src-tauri/target/release/puresurvive.exe"
if ($exe.LastWriteTime -lt (Get-Item "$PSScriptRoot/dist/index.html").LastWriteTime) { throw 'Rebuild the desktop binary after the frontend.' }
$dir=New-Item -ItemType Directory -Force "$PSScriptRoot/release"
Copy-Item $exe.FullName "$dir/PureSurvive.exe" -Force
Copy-Item "$PSScriptRoot/src-tauri/target/release/WebView2Loader.dll" $dir -Force
$guard="$PSScriptRoot/src-tauri/esov1-guard"
if (-not (Test-Path -LiteralPath "$guard/Eso.Studio.exe" -PathType Leaf)) { throw '缺少 ESOV1 2.0 Guard 运行时' }
if (Test-Path -LiteralPath "$dir/esov1") { Remove-Item -LiteralPath "$dir/esov1" -Recurse -Force }
New-Item -ItemType Directory -Force "$dir/esov1" | Out-Null
Copy-Item -LiteralPath $guard -Destination "$dir/esov1/guard" -Recurse -Force
Compress-Archive -Path "$dir/PureSurvive.exe","$dir/WebView2Loader.dll","$dir/minecraft-launcher-lib-LICENSE.txt","$dir/esov1" -DestinationPath "$PSScriptRoot/PureSurvive-Windows-x64.zip" -Force
