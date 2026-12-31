$ErrorActionPreference='Stop'
$exe=Get-Item "$PSScriptRoot/src-tauri/target/release/puresurvive.exe"
if ($exe.LastWriteTime -lt (Get-Item "$PSScriptRoot/dist/index.html").LastWriteTime) { throw 'Rebuild the desktop binary after the frontend.' }
$dir=New-Item -ItemType Directory -Force "$PSScriptRoot/release"
Copy-Item $exe.FullName "$dir/PureSurvive.exe" -Force
Copy-Item "$PSScriptRoot/src-tauri/target/release/WebView2Loader.dll" $dir -Force
Compress-Archive -Path "$dir/PureSurvive.exe","$dir/WebView2Loader.dll","$dir/minecraft-launcher-lib-LICENSE.txt" -DestinationPath "$PSScriptRoot/PureSurvive-Windows-x64.zip" -Force
